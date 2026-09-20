//! CalDAV calendar integration.

use anyhow::{Context, Result};
use chrono::{Local, NaiveDate, TimeZone, Utc};
use std::time::Duration;
use crate::config::CalDavConfig;

#[derive(Debug, Clone)]
pub struct Event {
    pub summary: String,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
}

pub fn get_todays_events(config: &CalDavConfig, date: Option<NaiveDate>) -> Result<Vec<Event>> {
    let today = date.unwrap_or_else(|| Local::now().date_naive());

    // Build CalDAV REPORT request for today's events
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()?;

    // The local day expressed in UTC, as the time-range filter requires.
    let day_start = Local
        .from_local_datetime(&today.and_hms_opt(0, 0, 0).unwrap())
        .single()
        .context("ambiguous local midnight")?;
    let day_end = day_start + chrono::Duration::days(1);
    let start = day_start.with_timezone(&Utc).format("%Y%m%dT%H%M%SZ").to_string();
    let end = day_end.with_timezone(&Utc).format("%Y%m%dT%H%M%SZ").to_string();

    let report_body = format!(r#"<?xml version="1.0" encoding="utf-8" ?>
<C:calendar-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop>
    <D:getetag/>
    <C:calendar-data/>
  </D:prop>
  <C:filter>
    <C:comp-filter name="VCALENDAR">
      <C:comp-filter name="VEVENT">
        <C:time-range start="{}" end="{}"/>
      </C:comp-filter>
    </C:comp-filter>
  </C:filter>
</C:calendar-query>"#, start, end);

    let response = client
        .request(reqwest::Method::from_bytes(b"REPORT").unwrap(), &config.url)
        .basic_auth(&config.username, Some(&config.password))
        .header("Content-Type", "application/xml")
        .header("Depth", "1")
        .body(report_body)
        .send()
        .with_context(|| "Failed to fetch calendar events")?;

    if !response.status().is_success() {
        eprintln!("CalDAV request failed: {}", response.status());
        return Ok(Vec::new());
    }

    let body = response.text()?;

    // Parse iCal data from response
    let events = parse_caldav_response(&body, today)?;

    Ok(events)
}

fn parse_caldav_response(xml: &str, _today: NaiveDate) -> Result<Vec<Event>> {
    let mut events = Vec::new();

    // Find calendar-data sections (handle both CDATA and non-CDATA)
    for calendar_data in xml.split("<calendar-data").skip(1) {
        // Find the end of this calendar-data element
        if let Some(end_tag) = calendar_data.find("</calendar-data>") {
            let data_section = &calendar_data[..end_tag];

            // Extract the actual iCal content
            let ical = if let Some(cdata_start) = data_section.find("<![CDATA[") {
                // CDATA wrapped
                let start = cdata_start + 9;
                if let Some(cdata_end) = data_section[start..].find("]]>") {
                    &data_section[start..start + cdata_end]
                } else {
                    continue;
                }
            } else if let Some(start) = data_section.find('>') {
                // Regular content
                &data_section[start + 1..]
            } else {
                continue;
            };

            // Extract SUMMARY
            if let Some(summary) = extract_field(ical, "SUMMARY") {
                let start_time = extract_time(ical, "DTSTART");
                let end_time = extract_time(ical, "DTEND");

                events.push(Event {
                    summary,
                    start_time,
                    end_time,
                });
            }
        }
    }

    // Sort by start time
    events.sort_by(|a, b| a.start_time.cmp(&b.start_time));

    Ok(events)
}

fn extract_field(ical: &str, field: &str) -> Option<String> {
    for line in ical.lines() {
        let line = line.trim();
        if line.starts_with(field) {
            // Handle both "SUMMARY:value" and "SUMMARY;PARAM=x:value"
            if let Some(colon) = line.find(':') {
                return Some(line[colon + 1..].trim().to_string());
            }
        }
    }
    None
}

fn extract_time(ical: &str, field: &str) -> Option<String> {
    for line in ical.lines() {
        let line = line.trim();
        if line.starts_with(field) {
            // Format could be:
            // DTSTART:20231120T090000
            // DTSTART;VALUE=DATE:20231120
            // DTSTART;TZID=Australia/Melbourne:20251120T090000
            if let Some(colon) = line.rfind(':') {
                let value = &line[colon + 1..];
                // Check if it has time component (T in the value)
                if let Some(t_pos) = value.find('T') {
                    // Extract HH:MM from the time portion
                    let time_part = &value[t_pos + 1..];
                    if time_part.len() >= 4 {
                        let hour = &time_part[0..2];
                        let min = &time_part[2..4];
                        return Some(format!("{}:{}", hour, min));
                    }
                }
                // All-day event (no time component)
                return None;
            }
        }
    }
    None
}
