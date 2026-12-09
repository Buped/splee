//! Uploaded tables, from lead imports and questionnaires: a CSV, or the first sheet of an Excel or OpenDocument file.

use std::io::Cursor;

use calamine::Reader;

use crate::error::{AppError, AppResult};

/// A table read from a file, a sheet or a database.
pub(super) struct Csv {
    pub(super) headers: Vec<String>,
    /// (line number in the file, cells)
    pub(super) rows: Vec<(usize, Vec<String>)>,
}

pub(super) fn parse_csv(bytes: &[u8]) -> AppResult<Csv> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let mut reader = csv::ReaderBuilder::new().flexible(true).trim(csv::Trim::All).from_reader(bytes);
    let to_strings = |r: &csv::ByteRecord| r.iter().map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>();
    let invalid = |e: csv::Error| AppError::BadRequest(format!("Couldn't read the CSV: {e}"));
    let headers = to_strings(reader.byte_headers().map_err(invalid)?);
    if headers.iter().all(String::is_empty) {
        return Err(AppError::BadRequest("The CSV has no header row".into()));
    }
    // Line numbers are counted here, not taken from the reader: it counts only \n, so a file saved with \r endings is all
    // line 1, and a record's position is where reading started, before the blank lines it skipped.
    let (mut at, mut line) = (0, 1);
    let mut rows = Vec::new();
    for record in reader.byte_records() {
        let record = record.map_err(invalid)?;
        let start = record.position().map_or(at, |p| p.byte() as usize);
        let start = start + bytes[start..].iter().take_while(|b| matches!(b, b'\r' | b'\n')).count();
        line += (at..start).filter(|&i| bytes[i] == b'\r' || (bytes[i] == b'\n' && (i == 0 || bytes[i - 1] != b'\r'))).count();
        at = start;
        rows.push((line, to_strings(&record)));
    }
    Ok(Csv { headers, rows })
}

/// How much an .xlsx or .ods may unzip to. Its sheet is read into memory whole, and a small file can unzip to gigabytes.
const MAX_UNZIPPED: u64 = 200 * 1024 * 1024;

/// The first sheet of an Excel or OpenDocument file, read like a CSV: its first row is the header and line numbers are
/// the sheet's row numbers. Blank rows are skipped, as the CSV reader skips blank lines.
pub(super) fn parse_spreadsheet(bytes: Vec<u8>) -> AppResult<Csv> {
    read_sheet(bytes).map(|(_, csv)| csv)
}

/// The sheet as `parse_spreadsheet` reads it, and the header's row number.
fn read_sheet(bytes: Vec<u8>) -> AppResult<(usize, Csv)> {
    let unreadable = |e: &dyn std::fmt::Display| AppError::BadRequest(format!("Couldn't read the spreadsheet: {e}"));
    // .xls isn't a zip, and only a zip can unzip to more than it is.
    if let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(&bytes)) {
        let unzipped: u64 = (0..zip.len()).filter_map(|i| zip.by_index_raw(i).ok().map(|f| f.size())).sum();
        if unzipped > MAX_UNZIPPED {
            return Err(AppError::BadRequest("The spreadsheet is too big. Save its first sheet as a CSV and import that.".into()));
        }
    }
    let mut book = calamine::open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(|e| unreadable(&e))?;
    let sheet = book.worksheet_range_at(0).ok_or_else(|| AppError::BadRequest("The spreadsheet has no sheets".into()))?;
    let sheet = sheet.map_err(|e| unreadable(&e))?;
    let first_row = sheet.start().map_or(0, |(row, _)| row as usize);
    let mut rows = sheet
        .rows()
        .enumerate()
        .map(|(i, cells)| (first_row + i + 1, cells.iter().map(|c| c.to_string().trim().to_string()).collect::<Vec<_>>()))
        .filter(|(_, cells)| cells.iter().any(|c| !c.is_empty()));
    let (header_line, headers) = rows.next().ok_or_else(|| AppError::BadRequest("The spreadsheet has no header row".into()))?;
    Ok((header_line, Csv { headers, rows: rows.collect() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_rows_keep_their_line_numbers_past_blank_lines() {
        let csv = parse_csv(b"\xEF\xBB\xBFemail\na@x.example\n\n\nb@x.example\r\n\r\nc@x.example\n  \nd@x.example").unwrap();
        let lines: Vec<_> = csv.rows.iter().map(|(line, cells)| (*line, cells[0].as_str())).collect();
        assert_eq!(lines, [(2, "a@x.example"), (5, "b@x.example"), (7, "c@x.example"), (8, ""), (9, "d@x.example")]);

        // \r endings, as Excel's CSV (Macintosh) saves, with a blank line and a quoted field running over two lines.
        let csv = parse_csv(b"\nemail\ra@x.example\r\rb@x.example\r\"c\r\nd\"\re@x.example\r\r").unwrap();
        let lines: Vec<_> = csv.rows.iter().map(|(line, cells)| (*line, cells[0].as_str())).collect();
        assert_eq!(lines, [(3, "a@x.example"), (5, "b@x.example"), (6, "c\r\nd"), (8, "e@x.example")]);
    }
}
