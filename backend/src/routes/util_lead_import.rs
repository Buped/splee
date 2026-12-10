use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::{Acquire, Postgres};
use uuid::Uuid;

use super::util_input;
use crate::error::AppResult;

const MAX_ERRORS: usize = 200;

/// A lead from a CSV row or the public API, before validation.
#[derive(Debug, Default, Deserialize)]
pub struct NewLead {
    /// Defaulted so a lead without one gets "Missing email" like any other bad row.
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub full_name: String,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub company_name: String,
    #[serde(default)]
    pub company_domain: String,
    #[serde(default)]
    pub linkedin_url: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub country_code: String,
    /// Kept in E.164, read by the lead's country or else the project's. One that can't be read is left out, not the lead.
    #[serde(default)]
    pub phone: String,
    #[serde(default, deserialize_with = "util_input::blank_as_none")]
    pub segment_id: Option<Uuid>,
    /// A code like "de" or a name like "German". One Splee doesn't write in is left out, not the lead.
    #[serde(default)]
    pub language: String,
    /// A specific fact about the lead's business to open the email with. The writer reads it as `personalization.hook`.
    #[serde(default)]
    pub hook: String,
    /// Short facts for the writer, separated by " | " in one cell, or a JSON array of strings.
    #[serde(default)]
    pub facts: String,
    /// The owner's own notes. The agent never reads them.
    #[serde(default)]
    pub notes: String,
    /// A first email written before import. With a body, it is kept as the lead's draft and the writer leaves the lead alone.
    #[serde(default)]
    pub email_subject: String,
    #[serde(default)]
    pub email_body: String,
    /// Only LinkedIn people search sets it.
    #[serde(skip)]
    pub linkedin_provider_id: String,
}

#[derive(Debug, Serialize)]
pub struct RowError {
    pub row: usize,
    pub error: String,
}

pub struct Outcome {
    pub imported: i64,
    pub skipped: i64,
    pub errors: Vec<RowError>,
}

#[derive(Default)]
struct Columns {
    email: Vec<Option<String>>,
    full_name: Vec<String>,
    first_name: Vec<String>,
    last_name: Vec<String>,
    title: Vec<String>,
    company_name: Vec<String>,
    company_domain: Vec<Option<String>>,
    linkedin_url: Vec<String>,
    city: Vec<String>,
    country_code: Vec<String>,
    phone: Vec<String>,
    segment_id: Vec<Option<Uuid>>,
    linkedin_provider_id: Vec<String>,
    language: Vec<&'static str>,
    personalization: Vec<serde_json::Value>,
    notes: Vec<String>,
    draft_subject: Vec<String>,
    draft_body: Vec<String>,
}

/// Validates and inserts leads into a project. Invalid, suppressed and duplicate emails are skipped.
/// `rows` pairs each lead with the row number reported back in errors.
///
/// Leads from LinkedIn (source "linkedin") come without an email. They're told apart by their LinkedIn profile instead, and
/// skipped when their company's domain is on the do-not-contact list.
///
/// `db` is a pool, or a transaction the insert joins, as the campaign import's (campaign_imports.rs) does.
pub async fn insert<'c>(
    db: impl Acquire<'c, Database = Postgres>,
    org_id: Uuid,
    project_id: Uuid,
    source: &str,
    rows: Vec<(usize, NewLead)>,
) -> AppResult<Outcome> {
    let linkedin = source == "linkedin";
    let mut tx = db.begin().await?;
    // Email-less leads have no unique index to fall back on, so two LinkedIn imports into a project take turns.
    if linkedin {
        sqlx::query("select pg_advisory_xact_lock(hashtextextended('linkedin-leads:' || $1::text, 0))").bind(project_id).execute(&mut *tx).await?;
    }
    let suppressed: HashSet<String> = sqlx::query_scalar::<_, String>(super::suppression_lists::SUPPRESSED_VALUES)
        .bind(org_id)
        .bind(project_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .collect();
    let mut seen: HashSet<String> = sqlx::query_scalar::<_, String>("select email::text from leads where project_id = $1 and email is not null")
        .bind(project_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .collect();
    let mut profiles: HashSet<String> = HashSet::new();
    if linkedin {
        let links: Vec<String> = sqlx::query_scalar("select linkedin_url from leads where project_id = $1 and linkedin_url <> ''")
            .bind(project_id)
            .fetch_all(&mut *tx)
            .await?;
        profiles.extend(links.iter().filter_map(|l| profile_key(l)));
    }
    let project_country: Option<String> =
        sqlx::query_scalar("select company ->> 'country_code' from projects where id = $1").bind(project_id).fetch_one(&mut *tx).await?;
    let segments: HashSet<Uuid> = sqlx::query_scalar::<_, Uuid>("select id from segments where project_id = $1 and archived_at is null")
        .bind(project_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .collect();

    let total = rows.len() as i64;
    let mut errors = Vec::new();
    let mut cols = Columns::default();
    for (row, lead) in rows {
        let profile = profile_key(&lead.linkedin_url);
        let company_domain = util_input::domain(&lead.company_domain);
        let error = match util_input::email(&lead.email) {
            None if linkedin && lead.email.trim().is_empty() => match &profile {
                None => Err("Missing LinkedIn profile".to_string()),
                Some(_) if company_domain.as_ref().is_some_and(|d| suppressed.contains(d)) => Err("On the do-not-contact list".to_string()),
                Some(_) if lead.segment_id.is_some_and(|s| !segments.contains(&s)) => Err("Unknown or archived campaign".to_string()),
                Some(p) if !profiles.insert(p.clone()) => Err("Already a lead".to_string()),
                Some(_) => Ok(None),
            },
            None if lead.email.trim().is_empty() => Err("Missing email".to_string()),
            None => Err(format!("Invalid email: {}", lead.email.trim())),
            Some(email) => {
                let domain = email.rsplit('@').next().unwrap_or_default();
                if suppressed.contains(&email) || suppressed.contains(domain) {
                    Err(format!("Suppressed: {email}"))
                } else if lead.segment_id.is_some_and(|s| !segments.contains(&s)) {
                    Err("Unknown or archived campaign".to_string())
                } else if !seen.insert(email.clone()) || (linkedin && profile.as_ref().is_some_and(|p| !profiles.insert(p.clone()))) {
                    Err(format!("Duplicate: {email}"))
                } else {
                    Ok(Some(email))
                }
            }
        };
        let email = match error {
            Ok(email) => email,
            Err(error) => {
                if errors.len() < MAX_ERRORS {
                    errors.push(RowError { row, error });
                }
                continue;
            }
        };

        let mut first = lead.first_name.trim().to_string();
        let mut last = lead.last_name.trim().to_string();
        let mut full = lead.full_name.trim().to_string();
        if full.is_empty() {
            full = format!("{first} {last}").trim().to_string();
        } else if first.is_empty() && last.is_empty() {
            let (f, l) = full.split_once(' ').unwrap_or((&full, ""));
            (first, last) = (f.to_string(), l.trim().to_string());
        }
        cols.email.push(email);
        cols.full_name.push(full);
        cols.first_name.push(first);
        cols.last_name.push(last);
        cols.title.push(lead.title.trim().to_string());
        cols.company_name.push(lead.company_name.trim().to_string());
        cols.company_domain.push(company_domain);
        cols.linkedin_url.push(lead.linkedin_url.trim().to_string());
        cols.city.push(lead.city.trim().to_string());
        let country = country_code(&lead.country_code);
        let read_by = if country.is_empty() { project_country.as_deref().unwrap_or_default() } else { &country };
        cols.phone.push(crate::phone::normalize(&lead.phone, read_by).unwrap_or_default());
        cols.country_code.push(country);
        cols.segment_id.push(lead.segment_id);
        cols.linkedin_provider_id.push(lead.linkedin_provider_id.trim().to_string());
        cols.language.push(crate::language::parse(&lead.language).map_or("", |l| l.code));
        cols.personalization.push(personalization(&lead.hook, &lead.facts));
        cols.notes.push(lead.notes.trim().to_string());
        cols.draft_subject.push(lead.email_subject.trim().to_string());
        cols.draft_body.push(lead.email_body.trim().replace("
", "
"));
    }

    let ids: Vec<Uuid> = sqlx::query_scalar(
        "insert into leads (project_id, source, email, full_name, first_name, last_name, title, company_name,
           company_domain, linkedin_url, city, country_code, segment_id, linkedin_provider_id, phone, language, personalization, notes)
         select $1, $2, * from unnest($3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::text[],
           $9::text[], $10::text[], $11::text[], $12::text[], $13::uuid[], $14::text[], $15::text[], $16::text[], $17::jsonb[], $18::text[])
         on conflict (project_id, email) do nothing returning id",
    )
    .bind(project_id)
    .bind(source)
    .bind(&cols.email)
    .bind(&cols.full_name)
    .bind(&cols.first_name)
    .bind(&cols.last_name)
    .bind(&cols.title)
    .bind(&cols.company_name)
    .bind(&cols.company_domain)
    .bind(&cols.linkedin_url)
    .bind(&cols.city)
    .bind(&cols.country_code)
    .bind(&cols.segment_id)
    .bind(&cols.linkedin_provider_id)
    .bind(&cols.phone)
    .bind(&cols.language)
    .bind(&cols.personalization)
    .bind(&cols.notes)
    .fetch_all(&mut *tx)
    .await?;
    // Ready-written first emails become drafts of the leads this import created, so the writer never rewrites them.
    if cols.draft_body.iter().any(|b| !b.is_empty()) {
        sqlx::query(
            "insert into email_messages (project_id, lead_id, segment_id, direction, kind, step, subject, body, status, to_email, language)
             select l.project_id, l.id, l.segment_id, 'outbound', 'initial', 0, d.subject, d.body, 'draft', l.email, l.language
             from unnest($2::text[], $3::text[], $4::text[]) as d(email, subject, body)
             join leads l on l.project_id = $1 and l.email = d.email::citext and l.id = any($5)
             where d.body <> ''",
        )
        .bind(project_id)
        .bind(&cols.email)
        .bind(&cols.draft_subject)
        .bind(&cols.draft_body)
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    let imported = ids.len() as i64;
    Ok(Outcome { imported, skipped: total - imported, errors })
}

/// The facts of one cell: a JSON array of strings, or text with the facts separated by " | ". Blank ones are dropped.
fn parse_facts(raw: &str) -> Vec<String> {
    let raw = raw.trim();
    let items: Vec<String> = match serde_json::from_str::<Vec<String>>(raw) {
        Ok(list) if raw.starts_with('[') => list,
        _ => raw.split('|').map(str::to_string).collect(),
    };
    items.into_iter().map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect()
}

/// What the email writer reads as `leads.personalization`: `{"hook", "facts"}`, or `{}` when the row brings neither.
fn personalization(hook: &str, facts: &str) -> serde_json::Value {
    let (hook, facts) = (hook.trim(), parse_facts(facts));
    if hook.is_empty() && facts.is_empty() {
        return serde_json::json!({});
    }
    serde_json::json!({ "hook": hook, "facts": facts })
}

/// A LinkedIn profile's public id, lowercased, which tells two links to the same person apart from others.
pub(super) fn profile_key(url: &str) -> Option<String> {
    profile_id(url).map(str::to_lowercase)
}

/// The public id in a profile URL, like sam-lee in https://www.linkedin.com/in/sam-lee/.
pub fn profile_id(url: &str) -> Option<&str> {
    let id = url.split_once("linkedin.com/in/")?.1.split(['/', '?', '#']).next()?;
    (!id.is_empty()).then_some(id)
}

/// An ISO 3166-1 alpha-2 code like "GB", or "" for anything else, such as a country's full name, so imported leads
/// hold the same kind of code as the ones the agent finds.
pub fn country_code(raw: &str) -> String {
    let code = raw.trim().to_ascii_uppercase();
    if code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase()) { code } else { String::new() }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{country_code, parse_facts, personalization};

    #[test]
    fn keeps_only_two_letter_country_codes() {
        assert_eq!(country_code(" gb "), "GB");
        assert_eq!(country_code("United Kingdom"), "");
        assert_eq!(country_code("U1"), "");
    }

    #[test]
    fn reads_facts_separated_by_pipes_or_as_a_json_array() {
        assert_eq!(parse_facts(" Opened in 2019 | Ships to 12 countries |  | "), ["Opened in 2019", "Ships to 12 countries"]);
        assert_eq!(parse_facts(r#"["Opened in 2019", " Has a blog ", ""]"#), ["Opened in 2019", "Has a blog"]);
        assert_eq!(parse_facts("A single fact"), ["A single fact"]);
        assert!(parse_facts("  ").is_empty());
    }

    #[test]
    fn personalization_is_empty_unless_the_row_has_a_hook_or_facts() {
        assert_eq!(personalization("  ", ""), json!({}));
        assert_eq!(personalization(" Won an award ", "a | b"), json!({"hook": "Won an award", "facts": ["a", "b"]}));
        assert_eq!(personalization("", "only facts"), json!({"hook": "", "facts": ["only facts"]}));
    }
}
