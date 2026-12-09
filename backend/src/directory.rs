//! The company database the Companies page and the agent's `directory` tool search: businesses from Overture Maps' places
//! (https://docs.overturemaps.org/guides/places/), kept one row per website so each company appears once. The rows are
//! loaded into `directory_companies` outside this program.

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use std::sync::LazyLock;
use uuid::Uuid;

/// What to look for in the company database. The Companies page and the agent's `directory` tool both search with it.
pub struct Search {
    /// Word prefixes as a tsquery, from `prefixes`.
    words: Option<String>,
    country: Option<String>,
    city: Option<String>,
    category: Option<String>,
    has_email: bool,
    has_phone: bool,
    /// Leaves out the companies this project already has, so an agent searching again sees new ones.
    pub skip_project: Option<Uuid>,
    /// Only these domains, like the rows ticked on the Companies page.
    pub domains: Option<Vec<String>>,
    /// Leaves out the domains on this org's dedup lists that cover `hide_project`, or only its lists for every project
    /// without one. None shows them, like "Include hidden companies".
    pub hide_org: Option<Uuid>,
    pub hide_project: Option<Uuid>,
}

impl Search {
    /// Blank filters are ignored. The error is a message for the person or model that sent `country`.
    pub fn new(
        q: Option<&str>,
        country: Option<&str>,
        city: Option<&str>,
        category: Option<&str>,
        has_email: bool,
        has_phone: bool,
    ) -> Result<Self, String> {
        fn blank(s: Option<&str>) -> Option<&str> {
            s.map(str::trim).filter(|s| !s.is_empty())
        }
        let country = blank(country).map(str::to_uppercase);
        if country.as_ref().is_some_and(|c| c.len() != 2 || !c.chars().all(|c| c.is_ascii_alphabetic())) {
            return Err("Pick a country by its two-letter code, like GB".into());
        }
        Ok(Self {
            words: q.and_then(prefixes),
            country,
            city: blank(city).map(str::to_string),
            category: blank(category).map(|c| c.to_lowercase().replace(' ', "_")),
            has_email,
            has_phone,
            skip_project: None,
            domains: None,
            hide_org: None,
            hide_project: None,
        })
    }

    fn bind<'q>(&'q self, sql: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
        sqlx::query(sql)
            .bind(&self.words)
            .bind(&self.country)
            .bind(&self.city)
            .bind(&self.category)
            .bind(self.has_email)
            .bind(self.has_phone)
            .bind(self.skip_project)
            .bind(&self.domains)
            .bind(self.hide_org)
            .bind(self.hide_project)
    }
}

/// $1 to $10 are Search::bind's, so a query's own values start at $11.
static FILTER: LazyLock<String> = LazyLock::new(|| {
    let hidden = crate::routes::dedup_lists::hidden("$9", "$10::uuid", "d.domain");
    format!(
        "from directory_companies d
    where ($1::text is null or search @@ to_tsquery('simple', $1))
      and ($2::text is null or country_code = $2)
      and ($3::text is null or lower(city) = lower($3))
      and ($4::text is null or categories @> array[$4])
      and (not $5 or email is not null)
      and (not $6 or phone is not null)
      and ($7::uuid is null or not exists (select 1 from companies c where c.project_id = $7 and c.domain = d.domain::citext))
      and ($8::text[] is null or d.domain = any($8))
      and ($9::uuid is null or not {hidden})"
    )
});

#[derive(Serialize, sqlx::FromRow)]
pub struct Listing {
    pub domain: String,
    pub name: String,
    pub website: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
    pub region: Option<String>,
    pub postcode: Option<String>,
    pub country_code: String,
    pub category: Option<String>,
}

/// A Listing's columns from `directory_companies d`.
pub const LISTING: &str = "d.domain, d.name, d.website, d.phone, d.email, d.address, d.city, d.region, d.postcode, d.country_code, d.category";

/// The matches, the most reliable listings first.
pub async fn search(db: &PgPool, search: &Search, limit: i64, offset: i64) -> sqlx::Result<Vec<Listing>> {
    let sql = format!("select {LISTING} {} order by confidence desc, domain limit $11 offset $12", *FILTER);
    let rows = search.bind(&sql).bind(limit).bind(offset).fetch_all(db).await?;
    rows.iter().map(Listing::from_row).collect()
}
/// A company from the database to add to a campaign, with why it fits.
pub struct Pick {
    pub domain: String,
    pub fit_score: i16,
    pub fit_reason: String,
}

/// Adds the picks to a campaign as new companies, where "Find people" picks them up like the ones the agent finds. Companies
/// already in the project, missing from the database, or whose domain or listed email is on the do-not-contact list are
/// skipped. The caller checks that the campaign belongs to the project. Returns how many were added.
pub async fn add(db: &PgPool, org_id: Uuid, project_id: Uuid, segment_id: Uuid, picks: &[Pick]) -> sqlx::Result<u64> {
    let domains: Vec<&str> = picks.iter().map(|p| p.domain.as_str()).collect();
    let scores: Vec<i16> = picks.iter().map(|p| p.fit_score).collect();
    let reasons: Vec<&str> = picks.iter().map(|p| p.fit_reason.as_str()).collect();
    let listed = crate::routes::suppression_lists::listed("$4", "$1", "d.email", "d.domain");
    // The category is the closest thing to a description the database has. "Find people" shows it to the agent.
    let sql = format!(
        "insert into companies (project_id, segment_id, domain, name, description, city, country_code, fit_score, fit_reason, source_url)
         select $1, $2, d.domain, d.name, coalesce(upper(left(d.category, 1)) || replace(substr(d.category, 2), '_', ' '), ''),
                coalesce(d.city, ''), d.country_code, p.score, p.reason, d.website
         from unnest($3::text[], $5::smallint[], $6::text[]) p(domain, score, reason)
         join directory_companies d on d.domain = p.domain
         where not exists (select 1 from suppressions s where s.org_id = $4
                           and s.value in (d.domain, d.email, split_part(d.email, '@', 2)))
           and not {listed}
         on conflict (project_id, domain) do nothing"
    );
    let done = sqlx::query(&sql)
        .bind(project_id)
        .bind(segment_id)
        .bind(&domains)
        .bind(org_id)
        .bind(&scores)
        .bind(&reasons)
        .execute(db)
        .await?;
    Ok(done.rows_affected())
}

/// The project's companies at these domains, for a find-people run on them, adding the ones it hasn't got to the campaign:
/// from the database where they're in it, and as the bare domain where they aren't. Excluded companies and ones whose domain,
/// or the email the database lists for it, is on a do-not-contact list are left out, as `add` leaves them out. The caller checks
/// that the campaign belongs to the project.
pub async fn companies_at(db: &PgPool, org_id: Uuid, project_id: Uuid, segment_id: Uuid, domains: &[String]) -> sqlx::Result<Vec<Uuid>> {
    let picks: Vec<Pick> = domains.iter().map(|d| Pick { domain: d.clone(), fit_score: 0, fit_reason: "Asked for by domain".into() }).collect();
    add(db, org_id, project_id, segment_id, &picks).await?;
    let listed = crate::routes::suppression_lists::listed("$3", "$1", "coalesce(d.email, '')", "w.domain");
    let wanted = format!(
        "select w.domain from unnest($2::citext[]) w(domain) left join directory_companies d on d.domain = w.domain
         where not exists (select 1 from suppressions s where s.org_id = $3 and s.value in (w.domain, d.email, split_part(d.email, '@', 2)))
           and not {listed}"
    );
    // The ones the database hasn't got. Its own statement, so the select below sees a company another request added at the same
    // moment, whose insert this one waited on.
    sqlx::query(&format!(
        "insert into companies (project_id, segment_id, domain, name)
         select $1, $4, w.domain, w.domain from ({wanted}) w where not exists (select 1 from directory_companies d where d.domain = w.domain)
         on conflict (project_id, domain) do nothing"
    ))
    .bind(project_id)
    .bind(domains)
    .bind(org_id)
    .bind(segment_id)
    .execute(db)
    .await?;
    sqlx::query_scalar(&format!("select c.id from companies c join ({wanted}) w on w.domain = c.domain where c.project_id = $1 and c.status <> 'excluded'"))
        .bind(project_id)
        .bind(domains)
        .bind(org_id)
        .fetch_all(db)
        .await
}

/// Every word as a prefix, so "dent" finds dental_clinic and general_dentistry, as a tsquery. Only letters and digits get
/// through, so a query can't hold tsquery syntax.
fn prefixes(q: &str) -> Option<String> {
    let words: Vec<String> = q.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| format!("{}:*", w.to_lowercase())).collect();
    (!words.is_empty()).then(|| words.join(" & "))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_search_becomes_word_prefixes() {
        assert_eq!(super::prefixes("Dentist  London"), Some("dentist:* & london:*".into()));
        assert_eq!(super::prefixes("o'brien & sons | !x"), Some("o:* & brien:* & sons:* & x:*".into()));
        assert_eq!(super::prefixes(" &|! "), None);
    }
}
