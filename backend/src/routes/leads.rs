use std::sync::LazyLock;

use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use super::suppressions;
use super::util_csv;
use super::util_input::{self, LEAD_STATUSES};
use super::util_pagination::{PageQuery, Paginated};
use super::util_scope;
use crate::auth::Auth;
use crate::error::{AppError, AppResult};
use crate::language;
use crate::models::{Company, EmailMessage, Lead, Ts};
use crate::ownership::{self, OwnerFilter};
use crate::state::AppState;
use crate::waterfall;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/projects/{id}/companies", get(list_companies))
        .route("/companies/{id}", patch(update_company))
        .route("/projects/{id}/leads", get(list_leads))
        .route("/projects/{id}/leads/export", get(export_leads))
        .route("/projects/{id}/leads/move", post(move_leads))
        .route("/projects/{id}/leads/delete", post(delete_leads))
        .route("/projects/{id}/leads/status", post(set_status))
        .route("/projects/{id}/leads/assign", post(assign_leads))
        .route("/projects/{id}/leads/find-emails", get(email_progress).post(find_emails))
        .route("/leads/{id}", get(get_lead).patch(update_lead).delete(remove_lead))
        .route("/leads/{id}/owner", put(set_owner))
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub segment_id: Option<Uuid>,
    pub status: Option<String>,
    pub q: Option<String>,
    /// "missing" keeps only leads without an email.
    pub email: Option<String>,
    /// "newest" (the default) puts the newest first.
    pub sort: Option<String>,
    /// Leads only: mine, unassigned or a member's id. See ownership::OwnerFilter.
    pub owner: Option<String>,
    /// Leads only: a code from language::LANGUAGES, matched against each lead's effective_language.
    pub language: Option<String>,
}

impl ListQuery {
    fn language(&self) -> AppResult<Option<&'static str>> {
        match self.language.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
            None => Ok(None),
            Some(raw) => language::parse(raw).map(|l| Some(l.code)).ok_or_else(|| AppError::BadRequest(format!("Splee doesn't write in {raw}"))),
        }
    }

    /// The order by, `default` without a sort. The tiebreaks keep pages stable.
    fn order(&self, alias: &str, default: &'static str) -> AppResult<String> {
        Ok(match self.sort.as_deref().filter(|s| !s.is_empty()) {
            None => default.replace("{a}", alias),
            Some("newest") => format!("{alias}.created_at desc, {alias}.id desc"),
            Some(_) => return Err(AppError::BadRequest("Sort by newest".into())),
        })
    }
}

const COMPANY_FILTER: &str = "from companies c where project_id = $1
       and ($2::uuid is null or segment_id = $2)
       and ($3::text is null or status = $3)
       and ($4::text is null or name ilike $4 or domain::text ilike $4)";

#[derive(Serialize, FromRow)]
pub struct CompanyRow {
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub company: Company,
}

async fn list_companies(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<ListQuery>,
    Query(page): Query<PageQuery>,
) -> AppResult<Json<Paginated<CompanyRow>>> {
    auth.project(&state.db, id).await?;
    Ok(Json(companies_page(&state.db, id, q, &page).await?))
}

/// A page of a project's companies, best fit first unless sorted. The caller checks the project belongs to its organization.
pub async fn companies_page(db: &PgPool, project_id: Uuid, q: ListQuery, page: &PageQuery) -> AppResult<Paginated<CompanyRow>> {
    let like = util_input::like_pattern(q.q.as_deref());
    let order = q.order("c", "{a}.fit_score desc, {a}.created_at desc, {a}.id desc")?;
    let status = q.status.filter(|s| !s.is_empty());
    let total: i64 = sqlx::query_scalar(&format!("select count(*) {COMPANY_FILTER}"))
        .bind(project_id)
        .bind(q.segment_id)
        .bind(&status)
        .bind(&like)
        .fetch_one(db)
        .await?;
    let items = sqlx::query_as::<_, CompanyRow>(&format!(
        "select c.* {COMPANY_FILTER} order by {order} limit $5 offset $6"
    ))
    .bind(project_id)
    .bind(q.segment_id)
    .bind(&status)
    .bind(&like)
    .bind(page.limit())
    .bind(page.offset())
    .fetch_all(db)
    .await?;
    Ok(Paginated { items, total })
}

#[derive(Deserialize)]
struct CompanyBody {
    status: String,
}

async fn update_company(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<CompanyBody>,
) -> AppResult<Json<Company>> {
    let company: Company = util_scope::load(&state.db, "companies", id, auth.org_id).await?;
    util_input::one_of("status", &body.status, &["new", "people_found", "no_people", "excluded"])?;
    let company = sqlx::query_as::<_, Company>("update companies set status = $2 where id = $1 returning *")
        .bind(company.id)
        .bind(&body.status)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(company))
}

#[derive(Serialize, FromRow)]
pub struct LeadRow {
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub lead: Lead,
    pub segment_name: Option<String>,
    pub last_email_status: Option<String>,
    /// The owner's name, or their email when they have none.
    pub owner_name: Option<String>,
    pub owner_email: Option<String>,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub effective: Effective,
}

/// The lead's own language as a campaign set to "Each lead's language" picks it, and where it came from: "set" on the lead,
/// their "country", their company's "site", or English by "default". See language.rs.
#[derive(Serialize, FromRow)]
pub struct Effective {
    pub effective_language: String,
    pub effective_language_source: String,
}

/// Select list for LeadRow. Callers append `where` on `l` (leads), `s` (segments) and `own` (language::OWN_JOIN).
pub static LEAD_ROW_SELECT: LazyLock<String> = LazyLock::new(|| {
    format!(
        "select l.*, s.name as segment_name,
           (select e.status from email_messages e where e.lead_id = l.id and e.direction = 'outbound'
             order by e.created_at desc limit 1) as last_email_status,
           coalesce(nullif(o.name, ''), o.email::text) as owner_name, o.email::text as owner_email,
           own.code as effective_language, own.source as effective_language_source
         from leads l left join segments s on s.id = l.segment_id left join users o on o.id = l.owner_id {}",
        *language::OWN_JOIN
    )
});

pub async fn lead_rows(db: &PgPool, ids: &[Uuid]) -> AppResult<Vec<LeadRow>> {
    Ok(sqlx::query_as::<_, LeadRow>(&format!("{} where l.id = any($1)", *LEAD_ROW_SELECT)).bind(ids).fetch_all(db).await?)
}

/// The Leads page's filters as $1 to $8, $6 and $7 an OwnerFilter. They need `own`, so count queries join language::OWN_JOIN.
fn lead_filter() -> String {
    format!(
        "where l.project_id = $1
           and ($2::uuid is null or l.segment_id = $2)
           and ($3::text is null or l.status = $3)
           and ($4::text is null or l.full_name ilike $4 or l.email::text ilike $4
                or l.company_name ilike $4 or l.title ilike $4)
           and (not $5 or l.email is null)
           and {}
           and ($8::text is null or own.code = $8)",
        ownership::sql("l", 6, 7)
    )
}

async fn list_leads(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<ListQuery>,
    Query(page): Query<PageQuery>,
) -> AppResult<Json<Paginated<LeadRow>>> {
    auth.project(&state.db, id).await?;
    Ok(Json(page_of(&state.db, id, Some(auth.user_id), q, &page).await?))
}

const NEWEST: &str = "{a}.created_at desc, {a}.id desc";

/// A page of a project's leads, newest first unless sorted. The caller checks the project belongs to its organization. `me` is
/// who "mine" means.
pub async fn page_of(db: &PgPool, project_id: Uuid, me: Option<Uuid>, q: ListQuery, page: &PageQuery) -> AppResult<Paginated<LeadRow>> {
    let like = util_input::like_pattern(q.q.as_deref());
    let order = q.order("l", NEWEST)?;
    let owner = OwnerFilter::parse(q.owner.as_deref(), me)?;
    let language = q.language()?;
    let status = q.status.filter(|s| !s.is_empty());
    let missing = q.email.as_deref() == Some("missing");
    let total: i64 = sqlx::query_scalar(&format!("select count(*) from leads l {} {}", *language::OWN_JOIN, lead_filter()))
        .bind(project_id)
        .bind(q.segment_id)
        .bind(&status)
        .bind(&like)
        .bind(missing)
        .bind(owner.mode())
        .bind(owner.user())
        .bind(language)
        .fetch_one(db)
        .await?;
    let items = sqlx::query_as::<_, LeadRow>(&format!("{} {} order by {order} limit $9 offset $10", *LEAD_ROW_SELECT, lead_filter()))
        .bind(project_id)
        .bind(q.segment_id)
        .bind(&status)
        .bind(&like)
        .bind(missing)
        .bind(owner.mode())
        .bind(owner.user())
        .bind(language)
        .bind(page.limit())
        .bind(page.offset())
        .fetch_all(db)
        .await?;
    Ok(Paginated { items, total })
}

/// Every lead matching the list filters, as a CSV download.
async fn export_leads(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>, Query(q): Query<ListQuery>) -> AppResult<Response> {
    let project = auth.project(&state.db, id).await?;
    let like = util_input::like_pattern(q.q.as_deref());
    let order = q.order("l", NEWEST)?;
    let owner = OwnerFilter::parse(q.owner.as_deref(), Some(auth.user_id))?;
    let language = q.language()?;
    let status = q.status.filter(|s| !s.is_empty());
    let rows = sqlx::query_as::<_, LeadRow>(&format!("{} {} order by {order}", *LEAD_ROW_SELECT, lead_filter()))
        .bind(id)
        .bind(q.segment_id)
        .bind(&status)
        .bind(&like)
        .bind(q.email.as_deref() == Some("missing"))
        .bind(owner.mode())
        .bind(owner.user())
        .bind(language)
        .fetch_all(&state.db)
        .await?;

    let header = [
        "full_name", "first_name", "last_name", "title", "email", "email_status", "phone", "company_name", "company_domain",
        "linkedin_url", "x_url", "city", "country_code", "campaign", "status", "last_email_status", "last_contacted_at", "created_at", "notes",
        "owner_email", "language",
    ];
    let records = rows.iter().map(|r| {
        let l = &r.lead;
        [
            l.full_name.clone(),
            l.first_name.clone(),
            l.last_name.clone(),
            l.title.clone(),
            l.email.clone().unwrap_or_default(),
            l.email_status.clone(),
            l.phone.clone(),
            l.company_name.clone(),
            l.company_domain.clone().unwrap_or_default(),
            l.linkedin_url.clone(),
            l.x_url.clone(),
            l.city.clone(),
            l.country_code.clone(),
            r.segment_name.clone().unwrap_or_default(),
            l.status.clone(),
            r.last_email_status.clone().unwrap_or_default(),
            l.last_contacted_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
            l.created_at.to_rfc3339(),
            l.notes.clone(),
            r.owner_email.clone().unwrap_or_default(),
            r.effective.effective_language.clone(),
        ]
    });
    let slug: String = project.domain.as_deref().unwrap_or(&project.name).chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' }).collect();
    util_csv::download(&format!("{}-leads.csv", slug.trim_matches('-')), &header, records)
}

#[derive(Serialize)]
pub struct LeadDetail {
    #[serde(flatten)]
    pub lead: Lead,
    pub segment_name: Option<String>,
    pub company: Option<Company>,
    pub emails: Vec<EmailMessage>,
    /// Opens and clicks of their emails that counted, oldest first.
    pub email_events: Vec<EmailEvent>,
    /// The owner's name, or their email when they have none.
    pub owner_name: Option<String>,
    pub owner_email: Option<String>,
    #[serde(flatten)]
    pub effective: Effective,
}

/// Lead with its company and every email in both directions, oldest first. The caller checks org access.
pub async fn detail(db: &PgPool, lead: Lead) -> AppResult<LeadDetail> {
    let segment_name: Option<String> = sqlx::query_scalar("select name from segments where id = $1")
        .bind(lead.segment_id)
        .fetch_optional(db)
        .await?;
    let company = sqlx::query_as::<_, Company>("select * from companies where id = $1")
        .bind(lead.company_id)
        .fetch_optional(db)
        .await?;
    let emails = sqlx::query_as::<_, EmailMessage>("select * from email_messages where lead_id = $1 order by created_at")
        .bind(lead.id)
        .fetch_all(db)
        .await?;
    let (owner_name, owner_email) = owner_of(db, &lead).await?;
    let email_events = email_events(db, lead.id).await?;
    let effective = sqlx::query_as::<_, Effective>(&format!(
        "select own.code as effective_language, own.source as effective_language_source from leads l {} where l.id = $1",
        *language::OWN_JOIN
    ))
    .bind(lead.id)
    .fetch_one(db)
    .await?;
    Ok(LeadDetail {
        lead,
        segment_name,
        company,
        emails,
        email_events,
        owner_name,
        owner_email,
        effective,
    })
}

/// An email's opens, or its clicks on one link, that counted. See tracking.rs.
#[derive(Serialize, FromRow, Debug)]
pub struct EmailEvent {
    email_id: Uuid,
    /// "open" or "click".
    kind: String,
    /// The clicked link's host and path, like acme.com/pricing.
    link: Option<String>,
    url: Option<String>,
    count: i64,
    first_at: Ts,
    last_at: Ts,
}

async fn email_events(db: &PgPool, lead_id: Uuid) -> sqlx::Result<Vec<EmailEvent>> {
    let mut events: Vec<EmailEvent> = sqlx::query_as(
        "select h.email_id, h.kind, null::text as link, k.url, count(*) as count, min(h.created_at) as first_at, max(h.created_at) as last_at
         from tracking_hits h left join tracked_links k on k.token = h.link_token
         where h.lead_id = $1 and h.filter_reason is null
         group by h.email_id, h.kind, k.url order by first_at",
    )
    .bind(lead_id)
    .fetch_all(db)
    .await?;
    for e in &mut events {
        e.link = e.url.as_deref().map(crate::tracking::link_label);
    }
    Ok(events)
}

/// The lead owner's name and email, the name falling back to the email like everywhere else.
async fn owner_of(db: &PgPool, lead: &Lead) -> sqlx::Result<(Option<String>, Option<String>)> {
    let found: Option<(String, String)> = sqlx::query_as("select coalesce(nullif(name, ''), email::text), email::text from users where id = $1")
        .bind(lead.owner_id)
        .fetch_optional(db)
        .await?;
    Ok(found.map_or((None, None), |(name, email)| (Some(name), Some(email))))
}

async fn get_lead(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>) -> AppResult<Json<LeadDetail>> {
    let lead: Lead = util_scope::load(&state.db, "leads", id, auth.org_id).await?;
    Ok(Json(detail(&state.db, lead).await?))
}

#[derive(Deserialize)]
struct LeadBody {
    status: Option<String>,
    email: Option<String>,
    title: Option<String>,
    full_name: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    linkedin_url: Option<String>,
    x_url: Option<String>,
    /// Blank clears it. Anything else is read as E.164, or by the lead's or the project's country.
    phone: Option<String>,
    company_name: Option<String>,
    notes: Option<String>,
    /// A code from language::LANGUAGES or its name. Blank goes back to their country and site.
    language: Option<String>,
}

/// The country a lead's number is read by when it has no + in front: theirs, else the project's own.
pub(crate) async fn phone_country(db: &PgPool, project_id: Uuid, lead_country: &str) -> sqlx::Result<String> {
    if !lead_country.trim().is_empty() {
        return Ok(lead_country.trim().to_string());
    }
    let project: Option<String> = sqlx::query_scalar("select company ->> 'country_code' from projects where id = $1").bind(project_id).fetch_one(db).await?;
    Ok(project.unwrap_or_default())
}

async fn update_lead(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<LeadBody>,
) -> AppResult<Json<LeadDetail>> {
    let lead: Lead = util_scope::load(&state.db, "leads", id, auth.org_id).await?;
    if let Some(status) = &body.status {
        util_input::one_of("status", status, LEAD_STATUSES)?;
    }
    // Blank clears a wrong address. Leads without one already exist, research leaves them when it finds none.
    let clear_email = body.email.as_deref().is_some_and(|raw| raw.trim().is_empty());
    let email = match body.email.as_deref() {
        Some(raw) if !clear_email => Some(util_input::email(raw).ok_or_else(|| AppError::BadRequest("Enter a valid email address".into()))?),
        _ => None,
    };
    // Blank clears it. Anything else has to hold an X handle, stored as https://x.com/<handle> like research writes it.
    let x_url = match body.x_url.as_deref().map(str::trim) {
        Some("") => Some(String::new()),
        Some(raw) => match x_profile_url(raw) {
            url if url.is_empty() => return Err(AppError::BadRequest("Enter an X profile link or @handle".into())),
            url => Some(url),
        },
        None => None,
    };
    let notes = util_input::notes(body.notes.as_deref())?;
    let phone = match body.phone.as_deref().map(str::trim) {
        Some("") => Some(String::new()),
        Some(raw) => {
            let country = phone_country(&state.db, lead.project_id, &lead.country_code).await?;
            let phone = crate::phone::normalize(raw, &country);
            Some(phone.ok_or_else(|| AppError::BadRequest("Enter the phone number with its country code, like +44 7700 900123".into()))?)
        }
        None => None,
    };
    let language = body.language.as_deref().map(language::lead_setting).transpose().map_err(AppError::BadRequest)?;
    let lead = sqlx::query_as::<_, Lead>(
        "update leads set
           status = coalesce($2, status),
           email = case when $11 then null else coalesce($3, email) end,
           email_status = case when $11 or ($3 is not null and $3 is distinct from email::text) then 'unknown' else email_status end,
           title = coalesce($4, title),
           full_name = coalesce($5, full_name),
           first_name = coalesce($6, first_name),
           last_name = coalesce($7, last_name),
           linkedin_url = coalesce($8, linkedin_url),
           company_name = coalesce($9, company_name),
           x_url = coalesce($10, x_url),
           notes = coalesce($12, notes),
           phone = coalesce($13, phone),
           language = coalesce($14, language)
         where id = $1 returning *",
    )
    .bind(lead.id)
    .bind(body.status)
    .bind(email)
    .bind(body.title.as_deref().map(str::trim))
    .bind(body.full_name.as_deref().map(str::trim))
    .bind(body.first_name.as_deref().map(str::trim))
    .bind(body.last_name.as_deref().map(str::trim))
    .bind(body.linkedin_url.as_deref().map(str::trim))
    .bind(body.company_name.as_deref().map(str::trim))
    .bind(x_url)
    .bind(clear_email)
    .bind(notes)
    .bind(phone)
    .bind(language)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(detail(&state.db, lead).await?))
}

/// An X profile link as someone typed it ("@acme", "twitter.com/acme", "https://x.com/acme/status/1") as https://x.com/<handle>,
/// or "" when there is no valid handle in it.
fn x_profile_url(raw: &str) -> String {
    let raw = raw.trim();
    let path = ["https://", "http://"].iter().fold(raw, |s, p| s.strip_prefix(p).unwrap_or(s));
    let path = path.strip_prefix("www.").unwrap_or(path);
    let handle = match path.split_once('/') {
        Some(("x.com" | "twitter.com" | "mobile.twitter.com", rest)) => rest.split(['/', '?', '#']).next().unwrap_or_default(),
        Some(_) => return String::new(),
        None => path.strip_prefix('@').unwrap_or(path),
    };
    let reserved = ["home", "search", "explore", "i", "intent", "share", "hashtag", "settings"];
    let valid = (1..=15).contains(&handle.len()) && handle.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if valid && !reserved.contains(&handle.to_lowercase().as_str()) { format!("https://x.com/{handle}") } else { String::new() }
}

#[derive(Deserialize)]
struct RemoveQuery {
    #[serde(default)]
    forget: bool,
}

async fn remove_lead(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>, Query(q): Query<RemoveQuery>) -> AppResult<Json<Value>> {
    let lead: Lead = util_scope::load(&state.db, "leads", id, auth.org_id).await?;
    erase(&state.db, auth.org_id, std::slice::from_ref(&lead), q.forget).await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct OwnerBody {
    /// A team member's id, or null for nobody.
    owner_id: Option<Uuid>,
}

/// Anyone on the team can give a lead to anyone on the team, or take it back.
async fn set_owner(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>, Json(body): Json<OwnerBody>) -> AppResult<Json<LeadDetail>> {
    let lead: Lead = util_scope::load(&state.db, "leads", id, auth.org_id).await?;
    ownership::assign(&state.db, auth.org_id, &[lead.id], body.owner_id).await?;
    let lead: Lead = util_scope::load(&state.db, "leads", id, auth.org_id).await?;
    Ok(Json(detail(&state.db, lead).await?))
}

/// Leads picked on the Leads page. Ids from another project are ignored.
#[derive(Deserialize)]
struct PickedLeads {
    ids: Vec<Uuid>,
    /// For a move, the campaign they join, or null for none.
    segment_id: Option<Uuid>,
    /// For a status change, the new status.
    status: Option<String>,
    /// For an assignment, the new owner, or null for nobody.
    owner_id: Option<Uuid>,
}

/// A page of the Leads table holds at most 100, so a bigger pick isn't from the page.
const MAX_PICKED: usize = 500;

async fn picked(state: &AppState, auth: &Auth, project_id: Uuid, body: &PickedLeads) -> AppResult<()> {
    auth.project(&state.db, project_id).await?;
    if body.ids.len() > MAX_PICKED {
        return Err(AppError::BadRequest(format!("Pick at most {MAX_PICKED} leads at a time")));
    }
    Ok(())
}

async fn move_leads(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>, Json(body): Json<PickedLeads>) -> AppResult<Json<Value>> {
    picked(&state, &auth, id, &body).await?;
    super::imports::check_segment(&state, id, body.segment_id).await?;
    let moved = sqlx::query("update leads set segment_id = $3 where project_id = $1 and id = any($2)")
        .bind(id)
        .bind(&body.ids)
        .bind(body.segment_id)
        .execute(&state.db)
        .await?
        .rows_affected();
    Ok(Json(json!({ "moved": moved })))
}

/// Leads already in the status are left alone.
async fn set_status(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>, Json(body): Json<PickedLeads>) -> AppResult<Json<Value>> {
    picked(&state, &auth, id, &body).await?;
    let status = body.status.as_deref().ok_or_else(|| AppError::BadRequest("Pick a status".into()))?;
    util_input::one_of("status", status, LEAD_STATUSES)?;
    let changed = sqlx::query("update leads set status = $3 where project_id = $1 and id = any($2) and status <> $3")
        .bind(id)
        .bind(&body.ids)
        .bind(status)
        .execute(&state.db)
        .await?
        .rows_affected();
    Ok(Json(json!({ "changed": changed })))
}

async fn assign_leads(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>, Json(body): Json<PickedLeads>) -> AppResult<Json<Value>> {
    picked(&state, &auth, id, &body).await?;
    let ids: Vec<Uuid> = sqlx::query_scalar("select id from leads where project_id = $1 and id = any($2)")
        .bind(id)
        .bind(&body.ids)
        .fetch_all(&state.db)
        .await?;
    let changed = ownership::assign(&state.db, auth.org_id, &ids, body.owner_id).await?;
    Ok(Json(json!({ "changed": changed })))
}

async fn delete_leads(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>, Json(body): Json<PickedLeads>) -> AppResult<Json<Value>> {
    picked(&state, &auth, id, &body).await?;
    let leads: Vec<Lead> = sqlx::query_as("select * from leads where project_id = $1 and id = any($2)")
        .bind(id)
        .bind(&body.ids)
        .fetch_all(&state.db)
        .await?;
    erase(&state.db, auth.org_id, &leads, false).await?;
    Ok(Json(json!({ "deleted": leads.len() })))
}

#[derive(Deserialize)]
struct FindEmails {
    #[serde(default)]
    ids: Vec<Uuid>,
    /// Instead of ids, every lead without an email that the Leads page's filters match.
    #[serde(default)]
    all: bool,
    #[serde(flatten)]
    filter: ListQuery,
}

/// Queues leads without an email for the email waterfall, ahead of the leads it finds on its own. A lead already searched
/// is searched again, which is how a search is retried.
async fn find_emails(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>, Json(body): Json<FindEmails>) -> AppResult<Json<Value>> {
    auth.project(&state.db, id).await?;
    if body.ids.len() > MAX_PICKED {
        return Err(AppError::BadRequest(format!("Pick at most {MAX_PICKED} leads at a time")));
    }
    if !crate::waterfall::connected(&state.db, id).await? {
        return Err(AppError::BadRequest("Connect an email finder or verifier under Integrations first".into()));
    }
    let ids: Vec<Uuid> = if body.all {
        let owner = OwnerFilter::parse(body.filter.owner.as_deref(), Some(auth.user_id))?;
        let language = body.filter.language()?;
        sqlx::query_scalar(&format!("select l.id from leads l {} {}", *language::OWN_JOIN, lead_filter()))
            .bind(id)
            .bind(body.filter.segment_id)
            .bind(body.filter.status.filter(|s| !s.is_empty()))
            .bind(util_input::like_pattern(body.filter.q.as_deref()))
            .bind(true)
            .bind(owner.mode())
            .bind(owner.user())
            .bind(language)
            .fetch_all(&state.db)
            .await?
    } else {
        body.ids
    };
    let queued = sqlx::query("update leads set email_search = 'queued', email_search_note = '' where project_id = $1 and email is null and id = any($2)")
        .bind(id)
        .bind(&ids)
        .execute(&state.db)
        .await?
        .rows_affected();
    waterfall::wake();
    Ok(Json(json!({ "queued": queued })))
}

/// How many of the project's leads wait for an email search, and how many more its organization can search this hour.
async fn email_progress(State(state): State<AppState>, auth: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    auth.project(&state.db, id).await?;
    let queued: i64 = sqlx::query_scalar("select count(*) from leads where project_id = $1 and email is null and email_search = 'queued'")
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    let room = (waterfall::HOURLY - waterfall::searched_last_hour(&state.db, auth.org_id).await?).max(0);
    Ok(Json(json!({ "queued": queued, "room": room, "hourly": waterfall::HOURLY })))
}

/// Deletes leads with their emails. With `forget`, their addresses go on the do-not-contact list first, so no later import or
/// search brings them back.
pub(super) async fn erase(db: &PgPool, org_id: Uuid, leads: &[Lead], forget: bool) -> AppResult<()> {
    if forget {
        suppressions::insert(db, org_id, leads.iter().filter_map(|l| l.email.as_deref())).await?;
    }
    let ids: Vec<Uuid> = leads.iter().map(|l| l.id).collect();
    sqlx::query("delete from leads where id = any($1)").bind(&ids).execute(db).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test]
    #[ignore = "needs Postgres"]
    async fn forgetting_a_lead_suppresses_them(db: PgPool) {
        let org: Uuid = sqlx::query_scalar("insert into organizations (name) values ('Acme') returning id").fetch_one(&db).await.unwrap();
        let project: Uuid = sqlx::query_scalar("insert into projects (org_id, name) values ($1, 'Acme') returning id").bind(org).fetch_one(&db).await.unwrap();
        let add = |name: &'static str, email: &'static str| {
            sqlx::query_as::<_, Lead>("insert into leads (project_id, full_name, email) values ($1, $2, $3) returning *")
                .bind(project)
                .bind(name)
                .bind(email)
                .fetch_one(&db)
        };
        let (sarah, marcus) = (add("Sarah Chen", "sarah@northwind.example").await.unwrap(), add("Marcus Webb", "marcus@fernway.example").await.unwrap());

        erase(&db, org, std::slice::from_ref(&sarah), true).await.unwrap();
        erase(&db, org, std::slice::from_ref(&marcus), false).await.unwrap();

        let leads: i64 = sqlx::query_scalar("select count(*) from leads").fetch_one(&db).await.unwrap();
        let suppressed: Vec<String> = sqlx::query_scalar("select value::text from suppressions where org_id = $1").bind(org).fetch_all(&db).await.unwrap();
        assert_eq!(leads, 0);
        assert_eq!(suppressed, ["sarah@northwind.example"]);
    }
}
