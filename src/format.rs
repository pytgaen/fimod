use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;
use std::io::{BufRead, Cursor, Read, Write};
use std::path::Path;

use anyhow::{bail, Context, Result};
use monty_types::MontyObject;
use serde::de::{DeserializeSeed, SeqAccess, Visitor};
use serde::ser::SerializeSeq;
use serde::Serializer as _;
use serde_json::ser::{CompactFormatter, Formatter, PrettyFormatter};
use serde_json::Value;

use crate::serde_compat::NativeNumbers;

/// Supported data formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataFormat {
    Json,
    JsonCompact,
    Ndjson,
    Yaml,
    Toml,
    Csv,
    Txt,
    Lines,
    Raw,
    Http,
}

/// Input format wrapper. `Raw` is forbidden in input position; the type
/// system enforces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal(DataFormat),
    Http,
}

/// Output format wrapper. `Http` is forbidden in output position; the type
/// system enforces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    Normal(DataFormat),
    Raw,
}

impl InputMode {
    /// Parse a CLI format name into an `InputMode`. Rejects `"raw"`.
    pub fn parse(name: &str) -> Result<Self> {
        let fmt = parse_format_name(name)?;
        match fmt {
            DataFormat::Http => Ok(InputMode::Http),
            DataFormat::Raw => bail!(
                "'raw' is output-only and cannot be used as input format \
                 (use set_output_format(\"raw\") for binary output)"
            ),
            normal => Ok(InputMode::Normal(normal)),
        }
    }
}

impl OutputMode {
    /// Parse a CLI format name into an `OutputMode`. Rejects `"http"`.
    pub fn parse(name: &str) -> Result<Self> {
        let fmt = parse_format_name(name)?;
        match fmt {
            DataFormat::Raw => Ok(OutputMode::Raw),
            DataFormat::Http => bail!("'http' is input-only and cannot be used as output format"),
            normal => Ok(OutputMode::Normal(normal)),
        }
    }
}

/// CSV-specific options.
#[derive(Debug, Clone)]
pub struct CsvOptions {
    /// Field delimiter for input (default: ',')
    pub delimiter: u8,
    /// Field delimiter for output (if None, uses `delimiter`)
    pub output_delimiter: Option<u8>,
    /// Read headerless rows as arrays unless explicit names are supplied.
    pub no_input_header: bool,
    /// Don't write a header line in output
    pub no_output_header: bool,
    /// Explicit column names for input and object-row output projection
    pub header_names: Option<Vec<String>>,
    /// Number of object rows to scan for output columns. 0 scans all rows.
    pub csv_scan: usize,
}

impl CsvOptions {
    /// Returns the effective output delimiter (falls back to input delimiter).
    pub fn effective_output_delimiter(&self) -> u8 {
        self.output_delimiter.unwrap_or(self.delimiter)
    }
}

impl Default for CsvOptions {
    fn default() -> Self {
        Self {
            delimiter: b',',
            output_delimiter: None,
            no_input_header: false,
            no_output_header: false,
            header_names: None,
            csv_scan: 1,
        }
    }
}

impl DataFormat {
    /// Detect format from file extension. Returns None if unknown.
    pub fn from_extension(path: &str) -> Option<DataFormat> {
        let ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase());

        match ext.as_deref() {
            Some("json") => Some(DataFormat::Json),
            Some("ndjson" | "jsonl") => Some(DataFormat::Ndjson),
            Some("yaml" | "yml") => Some(DataFormat::Yaml),
            Some("toml") => Some(DataFormat::Toml),
            Some("csv" | "tsv") => Some(DataFormat::Csv),
            Some("txt" | "text") => Some(DataFormat::Txt),
            _ => None,
        }
    }

    /// Parse a string into a serde_json::Value according to this format.
    /// For CSV, use `parse_csv()` instead to pass options.
    pub fn parse(&self, content: &str) -> Result<Value> {
        match self {
            DataFormat::Json | DataFormat::JsonCompact => {
                serde_json::from_str(content).context("Failed to parse JSON")
            }
            DataFormat::Ndjson => {
                let values: Result<Vec<Value>> = content
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        serde_json::from_str(l).with_context(|| {
                            format!(
                                "Failed to parse NDJSON line: {}",
                                l.chars().take(50).collect::<String>()
                            )
                        })
                    })
                    .collect();
                Ok(Value::Array(values?))
            }
            DataFormat::Yaml => serde_saphyr::from_str_with_options(content, yaml_options(content))
                .context("Failed to parse YAML"),
            DataFormat::Toml => toml::from_str::<toml::Table>(content)
                .map(|table| toml_to_json(toml::Value::Table(table)))
                .context("Failed to parse TOML"),
            DataFormat::Csv => {
                bail!("Use parse_csv() with CsvOptions for CSV format")
            }
            DataFormat::Txt => Ok(Value::String(content.to_string())),
            DataFormat::Lines => {
                let lines: Vec<Value> = content
                    .lines()
                    .map(|l| Value::String(l.to_string()))
                    .collect();
                Ok(Value::Array(lines))
            }
            DataFormat::Raw => bail!("Raw format is output-only and cannot be used for input"),
            DataFormat::Http => {
                bail!("HTTP format is handled directly in the pipeline, not via parse()")
            }
        }
    }

    /// Serialize a serde_json::Value into a string according to this format.
    /// For CSV, use `serialize_csv()` instead to pass options.
    pub fn serialize(&self, value: &Value) -> Result<String> {
        match self {
            DataFormat::Json => serde_json::to_string_pretty(value)
                .context("Failed to serialize to JSON")
                .map(|mut s| {
                    s.push('\n');
                    s
                }),
            DataFormat::JsonCompact => serde_json::to_string(value)
                .context("Failed to serialize to compact JSON")
                .map(|mut s| {
                    s.push('\n');
                    s
                }),
            DataFormat::Ndjson => match value {
                Value::Array(arr) => {
                    let mut out = String::new();
                    for item in arr {
                        let line = serde_json::to_string(item)
                            .context("Failed to serialize NDJSON line")?;
                        out.push_str(&line);
                        out.push('\n');
                    }
                    Ok(out)
                }
                other => {
                    let line =
                        serde_json::to_string(other).context("Failed to serialize NDJSON")?;
                    Ok(format!("{line}\n"))
                }
            },
            DataFormat::Yaml => serde_saphyr::to_string(&NativeNumbers(value))
                .context("Failed to serialize to YAML"),
            DataFormat::Toml => {
                toml::to_string_pretty(&NativeNumbers(value)).context("Failed to serialize to TOML")
            }
            DataFormat::Csv => {
                bail!("Use serialize_csv() with CsvOptions for CSV format")
            }
            DataFormat::Txt => match value {
                Value::String(s) => Ok(s.clone()),
                other => serde_json::to_string(other).context("Failed to stringify for TXT"),
            },
            DataFormat::Lines => match value {
                Value::Array(arr) => {
                    let mut out = String::new();
                    for item in arr {
                        match item {
                            Value::String(s) => out.push_str(s),
                            other => {
                                let s = serde_json::to_string(other)
                                    .context("Failed to stringify line")?;
                                out.push_str(&s);
                            }
                        }
                        out.push('\n');
                    }
                    Ok(out)
                }
                Value::String(s) => Ok(format!("{s}\n")),
                other => {
                    let s =
                        serde_json::to_string(other).context("Failed to stringify for lines")?;
                    Ok(format!("{s}\n"))
                }
            },
            DataFormat::Raw => {
                bail!("Raw format is handled as binary pass-through, not via serialize()")
            }
            DataFormat::Http => {
                bail!("HTTP format is input-only and cannot be used for output")
            }
        }
    }
}

/// YAML parse options with size limits that scale with the input.
///
/// `serde-saphyr`'s default budget caps any document at 250,000 nodes, which
/// ordinary data files exceed (about 23,000 five-field records). Without
/// aliases, nodes and events grow linearly with the input bytes, so these
/// limits only stop alias expansion; the defaults remain the floor, and alias
/// and depth limits are unchanged.
fn yaml_options(content: &str) -> serde_saphyr::Options {
    let input_bytes = content.len();
    let mut budget = serde_saphyr::Budget::default();
    budget.max_nodes = budget.max_nodes.max(input_bytes.saturating_mul(2));
    budget.max_events = budget.max_events.max(input_bytes.saturating_mul(4));
    budget.max_total_scalar_bytes = budget.max_total_scalar_bytes.max(input_bytes);
    let mut options = serde_saphyr::Options::default();
    options.budget = Some(budget);
    options
}

/// Converts parsed TOML into the JSON value model.
///
/// Datetimes become their RFC 3339 text (`2024-01-02T03:04:05Z`, `2024-01-02`,
/// `03:04:05`). Deserializing straight into `serde_json::Value` would instead
/// leak the `toml` crate's private `{"$__toml_private_datetime": ...}` wrapper.
/// Non-finite floats become `null`, as `serde_json::Value` cannot hold them.
fn toml_to_json(value: toml::Value) -> Value {
    match value {
        toml::Value::String(s) => Value::String(s),
        toml::Value::Integer(i) => Value::from(i),
        toml::Value::Float(f) => serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number),
        toml::Value::Boolean(b) => Value::Bool(b),
        toml::Value::Datetime(datetime) => Value::String(datetime.to_string()),
        toml::Value::Array(items) => Value::Array(items.into_iter().map(toml_to_json).collect()),
        toml::Value::Table(table) => Value::Object(
            table
                .into_iter()
                .map(|(key, value)| (key, toml_to_json(value)))
                .collect(),
        ),
    }
}

/// Stream a top-level JSON array as NDJSON without materializing the full array.
///
/// Each array element is parsed as a `serde_json::Value`, serialized as compact
/// JSON, written with a trailing newline, then dropped before reading the next
/// element. Memory is therefore bounded by the largest element, not by the full
/// input file.
pub fn stream_json_array_to_ndjson<R, W>(reader: R, mut writer: W) -> Result<()>
where
    R: Read,
    W: Write,
{
    let mut deserializer = serde_json::Deserializer::from_reader(reader);
    JsonArrayNdjsonSeed {
        writer: &mut writer,
    }
    .deserialize(&mut deserializer)
    .context("Failed to stream JSON array to NDJSON")?;
    deserializer
        .end()
        .context("Failed to parse trailing data after JSON array")?;
    writer.flush().context("Failed to flush NDJSON output")?;
    Ok(())
}

/// Stream NDJSON values as a pretty-printed top-level JSON array.
///
/// Empty lines are ignored and each non-empty line is dropped after it has
/// been serialized, bounding memory use to the largest input line.
pub fn stream_ndjson_to_json<R, W>(reader: R, writer: W) -> Result<()>
where
    R: BufRead,
    W: Write,
{
    stream_ndjson_to_json_with_formatter(reader, writer, PrettyFormatter::new())
}

/// Stream NDJSON values as a compact top-level JSON array.
pub fn stream_ndjson_to_json_compact<R, W>(reader: R, writer: W) -> Result<()>
where
    R: BufRead,
    W: Write,
{
    stream_ndjson_to_json_with_formatter(reader, writer, CompactFormatter)
}

fn stream_ndjson_to_json_with_formatter<R, W, F>(reader: R, writer: W, formatter: F) -> Result<()>
where
    R: BufRead,
    W: Write,
    F: Formatter,
{
    let mut serializer = serde_json::Serializer::with_formatter(writer, formatter);
    let mut sequence = serializer
        .serialize_seq(None)
        .context("Failed to start JSON output")?;

    for line in reader.lines() {
        let line = line.context("Failed to read NDJSON input")?;
        if line.trim().is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(&line).with_context(|| {
            format!(
                "Failed to parse NDJSON line: {}",
                line.chars().take(50).collect::<String>()
            )
        })?;
        sequence
            .serialize_element(&value)
            .context("Failed to serialize NDJSON value as JSON")?;
    }

    sequence.end().context("Failed to finish JSON output")?;
    let mut writer = serializer.into_inner();
    writer
        .write_all(b"\n")
        .context("Failed to finish JSON output")?;
    writer.flush().context("Failed to flush JSON output")?;
    Ok(())
}

struct JsonArrayNdjsonSeed<'a, W> {
    writer: &'a mut W,
}

impl<'de, W> DeserializeSeed<'de> for JsonArrayNdjsonSeed<'_, W>
where
    W: Write,
{
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> std::result::Result<(), D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_seq(JsonArrayNdjsonVisitor {
            writer: self.writer,
        })
    }
}

struct JsonArrayNdjsonVisitor<'a, W> {
    writer: &'a mut W,
}

impl<'de, W> Visitor<'de> for JsonArrayNdjsonVisitor<'_, W>
where
    W: Write,
{
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a top-level JSON array for streaming JSON to NDJSON")
    }

    fn visit_seq<A>(self, mut seq: A) -> std::result::Result<(), A::Error>
    where
        A: SeqAccess<'de>,
    {
        while let Some(item) = seq.next_element::<Value>()? {
            serde_json::to_writer(&mut *self.writer, &item).map_err(serde::de::Error::custom)?;
            self.writer
                .write_all(b"\n")
                .map_err(serde::de::Error::custom)?;
        }
        Ok(())
    }
}

fn csv_value_to_field(v: &Value) -> Cow<'_, str> {
    match v {
        Value::String(s) => Cow::Borrowed(s.as_str()),
        Value::Null => Cow::Borrowed(""),
        other => Cow::Owned(other.to_string()),
    }
}

fn collect_object_columns(columns: &mut Vec<String>, obj: &serde_json::Map<String, Value>) {
    for key in obj.keys() {
        if !columns.iter().any(|existing| existing == key) {
            columns.push(key.clone());
        }
    }
}

fn write_csv_array_record<W: Write>(wtr: &mut csv::Writer<W>, arr: &[Value]) -> csv::Result<()> {
    let fields: Vec<Cow<'_, str>> = arr.iter().map(csv_value_to_field).collect();
    wtr.write_record(fields.iter().map(|f| f.as_bytes()))
}

fn write_csv_object_record<W: Write>(
    wtr: &mut csv::Writer<W>,
    obj: &serde_json::Map<String, Value>,
    columns: &[String],
) -> csv::Result<()> {
    let fields: Vec<Cow<'_, str>> = columns
        .iter()
        .map(|col| {
            obj.get(col)
                .map(csv_value_to_field)
                .unwrap_or(Cow::Borrowed(""))
        })
        .collect();
    wtr.write_record(fields.iter().map(|f| f.as_bytes()))
}

/// Stream a top-level JSON array as CSV without materializing the full array
/// unless `opts.csv_scan == 0` requires a full column-union scan.
pub fn stream_json_array_to_csv<R, W>(reader: R, mut writer: W, opts: &CsvOptions) -> Result<()>
where
    R: Read,
    W: Write,
{
    let mut deserializer = serde_json::Deserializer::from_reader(reader);
    {
        let mut csv_writer = csv::WriterBuilder::new()
            .delimiter(opts.effective_output_delimiter())
            .from_writer(&mut writer);
        JsonArrayCsvSeed {
            writer: &mut csv_writer,
            opts,
        }
        .deserialize(&mut deserializer)
        .context("Failed to stream JSON array to CSV")?;
        csv_writer.flush().context("Failed to flush CSV writer")?;
    }
    deserializer
        .end()
        .context("Failed to parse trailing data after JSON array")?;
    writer.flush().context("Failed to flush CSV output")?;
    Ok(())
}

struct JsonArrayCsvSeed<'a, W: Write> {
    writer: &'a mut csv::Writer<W>,
    opts: &'a CsvOptions,
}

impl<'de, W> DeserializeSeed<'de> for JsonArrayCsvSeed<'_, W>
where
    W: Write,
{
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> std::result::Result<(), D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_seq(JsonArrayCsvVisitor {
            writer: self.writer,
            opts: self.opts,
        })
    }
}

struct JsonArrayCsvVisitor<'a, W: Write> {
    writer: &'a mut csv::Writer<W>,
    opts: &'a CsvOptions,
}

impl<'de, W> JsonArrayCsvVisitor<'_, W>
where
    W: Write,
{
    fn write_array_rows<A>(self, mut seq: A, first: Value) -> std::result::Result<(), A::Error>
    where
        A: SeqAccess<'de>,
    {
        if let Some(ref names) = self.opts.header_names {
            if !self.opts.no_output_header {
                self.writer
                    .write_record(names)
                    .map_err(serde::de::Error::custom)?;
            }
        }

        let first_arr = first.as_array().ok_or_else(|| {
            serde::de::Error::custom("CSV output: mixed rows (expected all arrays)")
        })?;
        write_csv_array_record(self.writer, first_arr).map_err(serde::de::Error::custom)?;

        while let Some(row) = seq.next_element::<Value>()? {
            let arr = row.as_array().ok_or_else(|| {
                serde::de::Error::custom("CSV output: mixed rows (expected all arrays)")
            })?;
            write_csv_array_record(self.writer, arr).map_err(serde::de::Error::custom)?;
        }

        Ok(())
    }

    fn write_object_rows<A>(self, mut seq: A, first: Value) -> std::result::Result<(), A::Error>
    where
        A: SeqAccess<'de>,
    {
        if let Some(columns) = &self.opts.header_names {
            if !self.opts.no_output_header {
                self.writer
                    .write_record(columns)
                    .map_err(serde::de::Error::custom)?;
            }

            let first_obj = first.as_object().ok_or_else(|| {
                serde::de::Error::custom("CSV output: each row must be an object or an array")
            })?;
            write_csv_object_record(self.writer, first_obj, columns)
                .map_err(serde::de::Error::custom)?;

            while let Some(row) = seq.next_element::<Value>()? {
                let obj = row.as_object().ok_or_else(|| {
                    serde::de::Error::custom("CSV output: mixed rows (expected all objects)")
                })?;
                write_csv_object_record(self.writer, obj, columns)
                    .map_err(serde::de::Error::custom)?;
            }

            return Ok(());
        }

        let mut columns = Vec::new();
        {
            let first_obj = first.as_object().ok_or_else(|| {
                serde::de::Error::custom("CSV output: each row must be an object or an array")
            })?;
            collect_object_columns(&mut columns, first_obj);
        }

        let full_scan = self.opts.csv_scan == 0;
        let mut buffered = vec![first];

        if full_scan {
            while let Some(row) = seq.next_element::<Value>()? {
                {
                    let obj = row.as_object().ok_or_else(|| {
                        serde::de::Error::custom("CSV output: mixed rows (expected all objects)")
                    })?;
                    collect_object_columns(&mut columns, obj);
                }
                buffered.push(row);
            }
        } else {
            while buffered.len() < self.opts.csv_scan {
                let Some(row) = seq.next_element::<Value>()? else {
                    break;
                };
                {
                    let obj = row.as_object().ok_or_else(|| {
                        serde::de::Error::custom("CSV output: mixed rows (expected all objects)")
                    })?;
                    collect_object_columns(&mut columns, obj);
                }
                buffered.push(row);
            }
        }

        if !self.opts.no_output_header {
            self.writer
                .write_record(&columns)
                .map_err(serde::de::Error::custom)?;
        }

        for row in &buffered {
            let obj = row.as_object().ok_or_else(|| {
                serde::de::Error::custom("CSV output: mixed rows (expected all objects)")
            })?;
            write_csv_object_record(self.writer, obj, &columns)
                .map_err(serde::de::Error::custom)?;
        }

        if !full_scan {
            while let Some(row) = seq.next_element::<Value>()? {
                let obj = row.as_object().ok_or_else(|| {
                    serde::de::Error::custom("CSV output: mixed rows (expected all objects)")
                })?;
                write_csv_object_record(self.writer, obj, &columns)
                    .map_err(serde::de::Error::custom)?;
            }
        }

        Ok(())
    }
}

impl<'de, W> Visitor<'de> for JsonArrayCsvVisitor<'_, W>
where
    W: Write,
{
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a top-level JSON array for streaming JSON to CSV")
    }

    fn visit_seq<A>(self, mut seq: A) -> std::result::Result<(), A::Error>
    where
        A: SeqAccess<'de>,
    {
        let Some(first) = seq.next_element::<Value>()? else {
            return Ok(());
        };

        if first.is_array() {
            self.write_array_rows(seq, first)
        } else if first.is_object() {
            self.write_object_rows(seq, first)
        } else {
            Err(serde::de::Error::custom(
                "CSV output: each row must be an object or an array",
            ))
        }
    }
}

impl std::fmt::Display for DataFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DataFormat::Json => write!(f, "json"),
            DataFormat::JsonCompact => write!(f, "json-compact"),
            DataFormat::Ndjson => write!(f, "ndjson"),
            DataFormat::Yaml => write!(f, "yaml"),
            DataFormat::Toml => write!(f, "toml"),
            DataFormat::Csv => write!(f, "csv"),
            DataFormat::Txt => write!(f, "txt"),
            DataFormat::Lines => write!(f, "lines"),
            DataFormat::Raw => write!(f, "raw"),
            DataFormat::Http => write!(f, "http"),
        }
    }
}

/// Parse a format name string (from CLI args).
pub fn parse_format_name(name: &str) -> Result<DataFormat> {
    match name.to_lowercase().as_str() {
        "json" => Ok(DataFormat::Json),
        "json-compact" => Ok(DataFormat::JsonCompact),
        "ndjson" | "jsonl" => Ok(DataFormat::Ndjson),
        "yaml" | "yml" => Ok(DataFormat::Yaml),
        "toml" => Ok(DataFormat::Toml),
        "csv" | "tsv" => Ok(DataFormat::Csv),
        "txt" => Ok(DataFormat::Txt),
        "lines" => Ok(DataFormat::Lines),
        "raw" => Ok(DataFormat::Raw),
        "http" => Ok(DataFormat::Http),
        _ => bail!(
            "Unknown format: '{name}'. Supported: json, json-compact, ndjson, yaml, toml, csv, txt, lines, raw, http"
        ),
    }
}

/// Resolve the format to use: explicit CLI arg > file extension > fallback.
pub fn resolve_format(
    explicit: Option<&str>,
    file_path: Option<&str>,
    fallback: DataFormat,
) -> Result<DataFormat> {
    if let Some(name) = explicit {
        return parse_format_name(name);
    }
    if let Some(path) = file_path {
        if let Some(fmt) = DataFormat::from_extension(path) {
            return Ok(fmt);
        }
    }
    Ok(fallback)
}

/// Parse CSV content into a serde_json::Value.
///
/// Returns `(Value, Option<Vec<String>>)`:
/// - When headers are present (from file or --csv-header): rows are objects, returns `Some(headers)`
/// - When headerless (--csv-no-input-header without --csv-header): rows are arrays, returns `None`
pub fn parse_csv(content: &str, opts: &CsvOptions) -> Result<(Value, Option<Vec<String>>)> {
    let (mut rdr, header_mode) = csv_reader(Cursor::new(content.as_bytes()), opts)?;

    match header_mode {
        HeaderMode::Named(headers) => {
            let record_to_obj = |record: &csv::StringRecord| -> Value {
                let mut obj = serde_json::Map::new();
                for (i, field) in record.iter().enumerate() {
                    let key = if i < headers.len() {
                        headers[i].clone()
                    } else {
                        format!("col{i}")
                    };
                    obj.insert(key, Value::String(field.to_string()));
                }
                Value::Object(obj)
            };

            let mut rows = Vec::new();
            for result in rdr.records() {
                let record = result.context("Failed to read CSV record")?;
                rows.push(record_to_obj(&record));
            }
            Ok((Value::Array(rows), Some(headers)))
        }
        HeaderMode::Headerless => {
            let record_to_array = |record: &csv::StringRecord| -> Value {
                Value::Array(
                    record
                        .iter()
                        .map(|f| Value::String(f.to_string()))
                        .collect(),
                )
            };

            let mut rows = Vec::new();
            for result in rdr.records() {
                let record = result.context("Failed to read CSV record")?;
                rows.push(record_to_array(&record));
            }
            Ok((Value::Array(rows), None))
        }
    }
}

enum HeaderMode {
    Named(Vec<String>),
    Headerless,
}

fn csv_reader<R: Read>(input: R, opts: &CsvOptions) -> Result<(csv::Reader<R>, HeaderMode)> {
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(opts.delimiter)
        .has_headers(!opts.no_input_header && opts.header_names.is_none())
        .from_reader(input);

    if opts.no_input_header && opts.header_names.is_none() {
        return Ok((rdr, HeaderMode::Headerless));
    }

    // With explicit names, headers() gives the first data row without consuming it.
    let first = rdr.headers().context("Failed to read CSV headers")?;
    let headers = opts
        .header_names
        .clone()
        .unwrap_or_else(|| first.iter().map(str::to_owned).collect());
    let mut seen = HashSet::with_capacity(headers.len());
    for name in &headers {
        if !seen.insert(name) {
            bail!("Duplicate CSV header {name:?}");
        }
    }
    // A short --csv-header leaves the remaining fields with generated names.
    for i in headers.len()..first.len() {
        let name = format!("col{i}");
        if seen.contains(&name) {
            bail!("Duplicate CSV header {name:?}");
        }
    }
    Ok((rdr, HeaderMode::Named(headers)))
}

/// Parse CSV content directly into a MontyObject, bypassing the serde_json::Value intermediate.
///
/// Returns `(MontyObject, Option<Vec<String>>)` with the same semantics as `parse_csv`:
/// - Named headers → `MontyObject::list` of `MontyObject::dict` entries, returns `Some(headers)`
/// - Headerless → `MontyObject::list` of `MontyObject::tuple` entries, returns `None`
///
/// This avoids the `parse_csv → json_to_monty` double allocation for the hot CSV→CSV path.
pub fn csv_to_monty(
    content: &str,
    opts: &CsvOptions,
) -> Result<(MontyObject, Option<Vec<String>>)> {
    let (mut rdr, header_mode) = csv_reader(Cursor::new(content.as_bytes()), opts)?;

    // Pre-allocate: assume ~60 bytes per row as a rough heuristic
    let estimated_rows = content.len() / 60;

    match header_mode {
        HeaderMode::Named(headers) => {
            let mut rows: Vec<MontyObject> = Vec::with_capacity(estimated_rows);
            for result in rdr.records() {
                let record = result.context("Failed to read CSV record")?;
                let pairs: Vec<(MontyObject, MontyObject)> = record
                    .iter()
                    .enumerate()
                    .map(|(i, field)| {
                        let key = if i < headers.len() {
                            headers[i].clone()
                        } else {
                            format!("col{i}")
                        };
                        (
                            MontyObject::string(key),
                            MontyObject::string(field.to_string()),
                        )
                    })
                    .collect();
                rows.push(MontyObject::dict(pairs));
            }
            Ok((MontyObject::list(rows), Some(headers)))
        }
        HeaderMode::Headerless => {
            let mut rows: Vec<MontyObject> = Vec::with_capacity(estimated_rows);
            for result in rdr.records() {
                let record = result.context("Failed to read CSV record")?;
                let fields: Vec<MontyObject> = record
                    .iter()
                    .map(|f| MontyObject::string(f.to_string()))
                    .collect();
                rows.push(MontyObject::tuple(fields));
            }
            Ok((MontyObject::list(rows), None))
        }
    }
}

/// Serialize a serde_json::Value (expected: array of objects) to CSV string.
pub fn serialize_csv(value: &Value, opts: &CsvOptions) -> Result<String> {
    let rows = value.as_array().ok_or_else(|| {
        anyhow::anyhow!(
            "CSV output expects an array of objects or an array of arrays, got {}. \
             Hint: your transform must return a list of dicts or a list of lists.",
            match value {
                Value::Object(_) => "an object",
                Value::String(_) => "a string",
                Value::Number(_) => "a number",
                Value::Bool(_) => "a boolean",
                Value::Null => "null",
                Value::Array(_) => unreachable!(),
            }
        )
    })?;

    if rows.is_empty() {
        return Ok(String::new());
    }

    let mut output = Vec::new();
    {
        let mut wtr = csv::WriterBuilder::new()
            .delimiter(opts.effective_output_delimiter())
            .from_writer(&mut output);

        if rows[0].is_array() {
            // Array-of-arrays mode: write header from --csv-header if provided
            if let Some(ref names) = opts.header_names {
                if !opts.no_output_header {
                    wtr.write_record(names)
                        .context("Failed to write CSV header")?;
                }
            }

            for row in rows {
                let arr = row.as_array().ok_or_else(|| {
                    anyhow::anyhow!("CSV output: mixed rows (expected all arrays)")
                })?;
                write_csv_array_record(&mut wtr, arr).context("Failed to write CSV record")?;
            }
        } else {
            // Array-of-objects mode
            let first_obj = rows[0].as_object().ok_or_else(|| {
                anyhow::anyhow!("CSV output: each row must be an object or an array")
            })?;
            let columns: Vec<String> = if let Some(ref names) = opts.header_names {
                names.clone()
            } else {
                let mut columns = Vec::new();
                collect_object_columns(&mut columns, first_obj);
                let scan_rows = if opts.csv_scan == 0 {
                    rows.len()
                } else {
                    opts.csv_scan.min(rows.len())
                };
                for row in rows.iter().skip(1).take(scan_rows.saturating_sub(1)) {
                    let obj = row.as_object().ok_or_else(|| {
                        anyhow::anyhow!("CSV output: mixed rows (expected all objects)")
                    })?;
                    collect_object_columns(&mut columns, obj);
                }
                columns
            };

            if !opts.no_output_header {
                wtr.write_record(&columns)
                    .context("Failed to write CSV header")?;
            }

            for row in rows {
                let obj = row.as_object().ok_or_else(|| {
                    anyhow::anyhow!("CSV output: mixed rows (expected all objects)")
                })?;
                write_csv_object_record(&mut wtr, obj, &columns)
                    .context("Failed to write CSV record")?;
            }
        }

        wtr.flush().context("Failed to flush CSV writer")?;
    }

    String::from_utf8(output).context("CSV output is not valid UTF-8")
}

/// Parse the delimiter CLI arg. Supports '\t' for tab.
pub fn parse_delimiter(s: &str) -> Result<u8> {
    match s {
        "\\t" | "\t" => Ok(b'\t'),
        s if s.len() == 1 => Ok(s.as_bytes()[0]),
        _ => bail!("Invalid CSV delimiter: '{s}'. Must be a single character or '\\t' for tab."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_extension() {
        assert_eq!(
            DataFormat::from_extension("data.json"),
            Some(DataFormat::Json)
        );
        assert_eq!(
            DataFormat::from_extension("data.yaml"),
            Some(DataFormat::Yaml)
        );
        assert_eq!(
            DataFormat::from_extension("data.yml"),
            Some(DataFormat::Yaml)
        );
        assert_eq!(
            DataFormat::from_extension("data.toml"),
            Some(DataFormat::Toml)
        );
        assert_eq!(
            DataFormat::from_extension("data.csv"),
            Some(DataFormat::Csv)
        );
        assert_eq!(
            DataFormat::from_extension("data.tsv"),
            Some(DataFormat::Csv)
        );
        assert_eq!(
            DataFormat::from_extension("data.txt"),
            Some(DataFormat::Txt)
        );
        assert_eq!(DataFormat::from_extension("data.unknown"), None);
        assert_eq!(DataFormat::from_extension("noext"), None);
    }

    #[test]
    fn test_parse_serialize_json() {
        let input = r#"{"name": "Alice", "age": 30}"#;
        let value = DataFormat::Json.parse(input).unwrap();
        assert_eq!(value["name"], "Alice");
        assert_eq!(value["age"], 30);

        let output = DataFormat::Json.serialize(&value).unwrap();
        let reparsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(reparsed, value);
    }

    #[test]
    fn test_parse_serialize_yaml() {
        let input = "name: Alice\nage: 30\n";
        let value = DataFormat::Yaml.parse(input).unwrap();
        assert_eq!(value["name"], "Alice");
        assert_eq!(value["age"], 30);

        let output = DataFormat::Yaml.serialize(&value).unwrap();
        assert!(output.contains("name: Alice"));
    }

    #[test]
    fn test_parse_serialize_toml() {
        let input = "name = \"Alice\"\nage = 30\n";
        let value = DataFormat::Toml.parse(input).unwrap();
        assert_eq!(value["name"], "Alice");
        assert_eq!(value["age"], 30);

        let output = DataFormat::Toml.serialize(&value).unwrap();
        assert!(output.contains("name = \"Alice\""));
    }

    #[test]
    fn test_parse_yaml_beyond_default_node_budget() {
        // 30,000 records of 5 fields = 330,001 nodes, above serde-saphyr's 250,000 default.
        let input: String = (0..30_000)
            .map(|i| format!("- {{id: {i}, name: u{i}, active: true, score: {i}, team: t}}\n"))
            .collect();
        let value = DataFormat::Yaml.parse(&input).unwrap();
        assert_eq!(value.as_array().unwrap().len(), 30_000);
        assert_eq!(value[29_999]["name"], "u29999");
    }

    #[test]
    fn test_parse_yaml_still_rejects_alias_expansion_bomb() {
        // 10^9 leaves from about 400 bytes: limits scale with the input, not with expansion.
        let mut input = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for i in 1..=8 {
            let refs = vec![format!("*a{}", i - 1); 10].join(", ");
            input.push_str(&format!("a{i}: &a{i} [{refs}]\n"));
        }
        let error = format!("{:#}", DataFormat::Yaml.parse(&input).unwrap_err());
        assert!(error.contains("budget breached"), "{error}");
    }

    #[test]
    fn test_parse_toml_datetimes_as_rfc3339_strings() {
        let input = "offset = 2024-01-02T03:04:05Z\nlocal = 2024-01-02T03:04:05\n\
                     date = 2024-01-02\ntime = 03:04:05.5\n\
                     [nested]\nlist = [2024-01-02, 2025-02-03]\n";
        let value = DataFormat::Toml.parse(input).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "offset": "2024-01-02T03:04:05Z",
                "local": "2024-01-02T03:04:05",
                "date": "2024-01-02",
                "time": "03:04:05.5",
                "nested": {"list": ["2024-01-02", "2025-02-03"]},
            })
        );
        let output = DataFormat::Toml.serialize(&value).unwrap();
        assert!(output.contains("date = \"2024-01-02\""), "{output}");
        assert!(!output.contains("toml_private"), "{output}");
    }

    #[test]
    fn test_parse_csv_with_header() {
        let input = "name,age\nAlice,30\nBob,25\n";
        let opts = CsvOptions::default();
        let (value, headers) = parse_csv(input, &opts).unwrap();
        let arr = value.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["name"], "Alice");
        assert_eq!(arr[0]["age"], "30");
        assert_eq!(arr[1]["name"], "Bob");
        assert_eq!(headers, Some(vec!["name".to_string(), "age".to_string()]));
    }

    #[test]
    fn test_parse_csv_no_input_header() {
        let input = "Alice,30\nBob,25\n";
        let opts = CsvOptions {
            no_input_header: true,
            ..Default::default()
        };
        let (value, headers) = parse_csv(input, &opts).unwrap();
        assert!(headers.is_none());
        let arr = value.as_array().unwrap();
        // Headerless rows are arrays, not objects
        assert_eq!(arr[0], serde_json::json!(["Alice", "30"]));
        assert_eq!(arr[1], serde_json::json!(["Bob", "25"]));
    }

    #[test]
    fn test_parse_csv_custom_header() {
        let input = "Alice,30\nBob,25\n";
        let opts = CsvOptions {
            header_names: Some(vec!["prenom".to_string(), "age".to_string()]),
            ..Default::default()
        };
        let (value, headers) = parse_csv(input, &opts).unwrap();
        let arr = value.as_array().unwrap();
        assert_eq!(arr[0]["prenom"], "Alice");
        assert_eq!(arr[0]["age"], "30");
        assert_eq!(headers, Some(vec!["prenom".to_string(), "age".to_string()]));
    }

    #[test]
    fn test_serialize_csv_with_header() {
        let value = serde_json::json!([
            {"name": "Alice", "age": "30"},
            {"name": "Bob", "age": "25"}
        ]);
        let opts = CsvOptions::default();
        let output = serialize_csv(&value, &opts).unwrap();
        let lines: Vec<&str> = output.trim().split('\n').collect();
        assert!(lines[0].contains("name"));
        assert!(lines[0].contains("age"));
        assert_eq!(lines.len(), 3); // header + 2 rows
    }

    #[test]
    fn test_serialize_csv_no_output_header() {
        let value = serde_json::json!([
            {"name": "Alice", "age": "30"}
        ]);
        let opts = CsvOptions {
            no_output_header: true,
            ..Default::default()
        };
        let output = serialize_csv(&value, &opts).unwrap();
        let lines: Vec<&str> = output.trim().split('\n').collect();
        assert_eq!(lines.len(), 1); // no header, just 1 data row
        assert!(!output.contains("name")); // no header names
    }

    #[test]
    fn test_serialize_csv_header_names_project_object_rows() {
        let value = serde_json::json!([
            {"a": 1, "b": 2},
            {"a": 3, "c": 99}
        ]);
        let opts = CsvOptions {
            header_names: Some(vec!["a".to_string(), "b".to_string(), "c".to_string()]),
            ..Default::default()
        };

        let output = serialize_csv(&value, &opts).unwrap().replace("\r\n", "\n");

        assert_eq!(output, "a,b,c\n1,2,\n3,,99\n");
    }

    #[test]
    fn test_serialize_csv_scan_zero_unions_all_object_rows() {
        let value = serde_json::json!([
            {"a": 1},
            {"b": 2},
            {"c": 3}
        ]);
        let opts = CsvOptions {
            csv_scan: 0,
            ..Default::default()
        };

        let output = serialize_csv(&value, &opts).unwrap().replace("\r\n", "\n");

        assert_eq!(output, "a,b,c\n1,,\n,2,\n,,3\n");
    }

    #[test]
    fn test_serialize_csv_field_stringification() {
        let value = serde_json::json!([
            {"s": "x", "n": 1, "b": true, "z": null, "o": {"k": 1}, "a": [1, 2]}
        ]);

        let output = serialize_csv(&value, &CsvOptions::default())
            .unwrap()
            .replace("\r\n", "\n");

        assert_eq!(
            output,
            "s,n,b,z,o,a\nx,1,true,,\"{\"\"k\"\":1}\",\"[1,2]\"\n"
        );
    }

    #[test]
    fn test_csv_delimiter_tab() {
        let input = "name\tage\nAlice\t30\n";
        let opts = CsvOptions {
            delimiter: b'\t',
            ..Default::default()
        };
        let (value, _) = parse_csv(input, &opts).unwrap();
        let arr = value.as_array().unwrap();
        assert_eq!(arr[0]["name"], "Alice");
        assert_eq!(arr[0]["age"], "30");
    }

    #[test]
    fn test_parse_txt() {
        let input = "Hello World\n";
        let value = DataFormat::Txt.parse(input).unwrap();
        assert_eq!(value, Value::String("Hello World\n".to_string()));
    }

    #[test]
    fn test_serialize_txt() {
        // String → raw output
        let value = Value::String("HELLO WORLD".to_string());
        let output = DataFormat::Txt.serialize(&value).unwrap();
        assert_eq!(output, "HELLO WORLD");

        // Non-string → JSON compact
        let value = serde_json::json!({"key": "value"});
        let output = DataFormat::Txt.serialize(&value).unwrap();
        assert_eq!(output, r#"{"key":"value"}"#);
    }

    #[test]
    fn test_parse_lines() {
        let input = "hello\nworld\n";
        let value = DataFormat::Lines.parse(input).unwrap();
        let arr = value.as_array().unwrap();
        assert_eq!(arr.len(), 2); // str::lines() strips trailing newline
        assert_eq!(arr[0], Value::String("hello".to_string()));
        assert_eq!(arr[1], Value::String("world".to_string()));
    }

    #[test]
    fn test_serialize_lines() {
        let value = serde_json::json!(["hello", "world"]);
        let output = DataFormat::Lines.serialize(&value).unwrap();
        assert_eq!(output, "hello\nworld\n");
    }

    #[test]
    fn test_serialize_lines_ndjson() {
        let value = serde_json::json!([{"name": "Alice"}, {"name": "Bob"}]);
        let output = DataFormat::Lines.serialize(&value).unwrap();
        assert!(output.contains(r#"{"name":"Alice"}"#));
        assert!(output.contains(r#"{"name":"Bob"}"#));
    }

    #[test]
    fn test_serialize_lines_single_value() {
        let value = Value::String("hello".to_string());
        let output = DataFormat::Lines.serialize(&value).unwrap();
        assert_eq!(output, "hello\n");

        let value = serde_json::json!(42);
        let output = DataFormat::Lines.serialize(&value).unwrap();
        assert_eq!(output, "42\n");
    }

    #[test]
    fn test_parse_format_name_lines() {
        let fmt = parse_format_name("lines").unwrap();
        assert_eq!(fmt, DataFormat::Lines);
    }

    #[test]
    fn test_detect_extension_ndjson() {
        assert_eq!(
            DataFormat::from_extension("data.ndjson"),
            Some(DataFormat::Ndjson)
        );
        assert_eq!(
            DataFormat::from_extension("data.jsonl"),
            Some(DataFormat::Ndjson)
        );
    }

    #[test]
    fn test_parse_ndjson() {
        let input = "{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n";
        let value = DataFormat::Ndjson.parse(input).unwrap();
        let arr = value.as_array().unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0]["a"], 1);
        assert_eq!(arr[1]["b"], 2);
        assert_eq!(arr[2]["c"], 3);
    }

    #[test]
    fn test_parse_ndjson_skip_empty() {
        let input = "{\"a\":1}\n\n{\"b\":2}\n\n";
        let value = DataFormat::Ndjson.parse(input).unwrap();
        let arr = value.as_array().unwrap();
        assert_eq!(arr.len(), 2);
    }

    #[test]
    fn test_serialize_ndjson() {
        let value = serde_json::json!([{"name": "Alice"}, {"name": "Bob"}]);
        let output = DataFormat::Ndjson.serialize(&value).unwrap();
        let lines: Vec<&str> = output.trim_end().split('\n').collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"name\":\"Alice\""));
        assert!(lines[1].contains("\"name\":\"Bob\""));
    }

    #[test]
    fn test_serialize_ndjson_single() {
        let value = serde_json::json!({"x": 42});
        let output = DataFormat::Ndjson.serialize(&value).unwrap();
        assert_eq!(output, "{\"x\":42}\n");
    }

    #[test]
    fn test_parse_format_name_ndjson() {
        assert_eq!(parse_format_name("ndjson").unwrap(), DataFormat::Ndjson);
        assert_eq!(parse_format_name("jsonl").unwrap(), DataFormat::Ndjson);
    }

    #[test]
    fn test_stream_json_array_to_ndjson() {
        let input = Cursor::new(
            br#"[
            {"name": "Alice"},
            {"name": "Bob"}
        ]"#,
        );
        let mut output = Vec::new();

        stream_json_array_to_ndjson(input, &mut output).unwrap();

        assert_eq!(
            String::from_utf8(output).unwrap(),
            "{\"name\":\"Alice\"}\n{\"name\":\"Bob\"}\n"
        );
    }

    #[test]
    fn test_stream_ndjson_to_pretty_json_skips_empty_lines_and_preserves_u64() {
        let input = Cursor::new(b"{\"name\":\"Alice\"}\n\n  \n{\"id\":18446744073709551615}\n");
        let mut output = Vec::new();

        stream_ndjson_to_json(input, &mut output).unwrap();

        assert_eq!(
            String::from_utf8(output).unwrap(),
            "[\n  {\n    \"name\": \"Alice\"\n  },\n  {\n    \"id\": 18446744073709551615\n  }\n]\n"
        );
    }

    #[test]
    fn test_stream_ndjson_to_compact_json() {
        let input = Cursor::new(b"{\"a\":1}\n{\"b\":2}\n");
        let mut output = Vec::new();

        stream_ndjson_to_json_compact(input, &mut output).unwrap();

        assert_eq!(
            String::from_utf8(output).unwrap(),
            "[{\"a\":1},{\"b\":2}]\n"
        );
    }

    #[test]
    fn test_stream_ndjson_to_json_reports_the_invalid_line() {
        let input = Cursor::new(b"{\"a\":1}\nnot-json\n");
        let mut output = Vec::new();

        let err = stream_ndjson_to_json_compact(input, &mut output).unwrap_err();

        assert!(
            format!("{err:#}").contains("Failed to parse NDJSON line: not-json"),
            "unexpected error: {err:#}"
        );
        assert!(
            !output.is_empty(),
            "streaming output must begin before a later line fails"
        );
    }

    #[test]
    fn test_stream_json_array_to_ndjson_rejects_non_array_root() {
        let input = Cursor::new(br#"{"name": "Alice"}"#);
        let mut output = Vec::new();

        let err = stream_json_array_to_ndjson(input, &mut output).unwrap_err();

        assert!(format!("{err:#}").contains("top-level JSON array"));
        assert!(output.is_empty());
    }

    #[test]
    fn test_stream_json_array_to_csv_empty_array() {
        let input = Cursor::new(br#"[]"#);
        let mut output = Vec::new();

        stream_json_array_to_csv(input, &mut output, &CsvOptions::default()).unwrap();

        assert_eq!(String::from_utf8(output).unwrap(), "");
    }

    #[test]
    fn test_stream_json_array_to_csv_scan_window() {
        let input = Cursor::new(br#"[{"a":1},{"b":2},{"c":3}]"#);
        let mut output = Vec::new();
        let opts = CsvOptions {
            csv_scan: 2,
            ..Default::default()
        };

        stream_json_array_to_csv(input, &mut output, &opts).unwrap();

        assert_eq!(
            String::from_utf8(output).unwrap().replace("\r\n", "\n"),
            "a,b\n1,\n,2\n,\n"
        );
    }

    #[test]
    fn test_resolve_format() {
        // Explicit takes priority
        let fmt = resolve_format(Some("yaml"), Some("data.json"), DataFormat::Json).unwrap();
        assert_eq!(fmt, DataFormat::Yaml);

        // Fall back to extension
        let fmt = resolve_format(None, Some("data.toml"), DataFormat::Json).unwrap();
        assert_eq!(fmt, DataFormat::Toml);

        // Fall back to default
        let fmt = resolve_format(None, None, DataFormat::Json).unwrap();
        assert_eq!(fmt, DataFormat::Json);

        // Unknown extension → fallback
        let fmt = resolve_format(None, Some("data.xyz"), DataFormat::Yaml).unwrap();
        assert_eq!(fmt, DataFormat::Yaml);
    }
}
