// Mirrors backend/src/models.rs and the response shapes in SPEC.md. Change them together.

import type { CampaignLanguage, LanguageCode, LanguageSource } from "./languages";

export type UUID = string;
export type Ts = string;

export interface User {
  id: UUID;
  email: string;
  name: string;
  created_at: Ts;
}

export type Role = "owner" | "admin" | "member";

export interface Organization {
  id: UUID;
  name: string;
  created_at: Ts;
}

export interface Me {
  user: User;
  org: Organization;
  role: Role;
  orgs: { id: UUID; name: string; role: Role }[];
  public_url: string;
  /** In the backend's OPERATOR_EMAILS, so the Companies page offers to load countries. */
  operator: boolean;
}

export type MailFamily = "google" | "microsoft";

export interface CompanyProfile {
  name?: string;
  description?: string;
  employees?: string;
  city?: string;
  country_code?: string;
  industry?: string;
  products?: string[];
  value_props?: string[];
  language?: string;
}

export type ProjectStatus = "researching" | "ready" | "active" | "paused" | "failed";

export interface Project {
  id: UUID;
  org_id: UUID | null;
  domain: string | null;
  business_description: string | null;
  name: string;
  status: ProjectStatus;
  company: CompanyProfile;
  created_by: UUID | null;
  created_at: Ts;
}

export interface FollowUp {
  delay_days: number;
  enabled: boolean;
  instructions: string;
}

export interface Targeting {
  industries?: string[];
  roles?: string[];
  company_sizes?: string[];
  countries?: string[];
  exclude_countries?: string[];
  keywords?: string[];
  exclude_keywords?: string[];
}

export interface ProjectSettings {
  project_id: UUID;
  daily_email_limit: number;
  timezone: string;
  send_days: number[]; // 1 = Monday ... 7 = Sunday
  send_start_hour: number;
  send_end_hour: number;
  /** Dates like "2026-12-25" when no first emails, follow-ups or LinkedIn steps go out, in the send window's time zone. */
  days_off: string[];
  follow_ups: FollowUp[];
  booking_link: string;
  auto_reply_mode: "off" | "approve" | "auto";
  auto_reply_instructions: string;
  sender_name: string;
  signature: string;
  tone: string;
  email_language: string;
  email_instructions: string;
  cta: string;
  max_words: number;
  channels: { email: boolean; linkedin: boolean };
  targeting: Targeting;
  paused: boolean;
  /** The most the project may spend on emails in a calendar month (UTC), $1 to $1,000,000. null is no cap. */
  monthly_cap_micros: number | null;
  /** A first email to a lead whose mail goes to Google or Microsoft goes out from a mailbox on the same provider when one has room. */
  match_provider: boolean;
  /** Send days and hours are counted in each lead's time zone, from their phone number or country, else in `timezone`. */
  lead_time_zone: boolean;
  /** Once a lead replies, the sequence stops for the project's other leads at the same company (same company or website). */
  stop_company_on_reply: boolean;
  /** The mailboxes that send its first emails, or null for all of the organization's. Threads keep their mailbox. */
  mailbox_ids: string[] | null;
  /** The most first emails a day to one company (company row or website), or null for no limit. Follow-ups never wait. */
  company_daily_limit: number | null;
}

/** GET /projects/:id/autopilot. Spend and leads count the current calendar month (UTC). */
/** GET /projects/:id/monthly-cap: the cap, what the month's sent emails cost, and whether cold emails wait for `resumes_at`. */
export interface MonthlyCap {
  project_id: UUID;
  monthly_cap_micros: number | null;
  spent_this_month_micros: number;
  reached: boolean;
  resumes_at: string | null;
}

export interface ProjectSummary extends Project {
  sent: number;
  replies: number;
  hot: number;
  active_segments: number;
  paused: boolean;
}

export interface ProjectDetail {
  project: Project;
  settings: ProjectSettings;
  latest_run: AgentRun | null;
}

export interface ProjectStats {
  totals: {
    leads: number;
    drafts: number;
    scheduled: number;
    sent: number;
    contacted: number; // leads with at least one email sent
    replies: number;
    hot: number;
    ai_cost_micros: number; // what Claude reports for the agent's runs
    email_cost_micros: number; // sent emails times each mailbox's cost_per_email_micros
    spend_micros: number; // ai + email
    cost_per_hot_micros: number | null;
  };
  daily: { date: string; sent: number; replies: number; hot: number }[];
  segments: SegmentWithStats[];
}

/** GET /projects/:id/analytics. Rates are null when nobody was emailed. Money is in micro-dollars, deal values in cents. */
export interface AnalyticsTotals extends Engagement {
  sent: number; // first emails and follow-ups
  contacted: number; // leads emailed
  delivered: number;
  replies: number;
  reply_rate: number | null; // replies / contacted
  hot: number;
  hot_rate: number | null;
  unsubscribes: number;
  bounced: number;
  bounce_rate: number | null;
  claude_cost_micros: number; // 0 with a mailbox filter, since runs don't belong to a mailbox
  email_cost_micros: number;
  spend_micros: number;
  cost_per_hot_micros: number | null;
}

export interface AnalyticsPoint {
  date: string; // the day, or the Monday that starts the week
  sent: number;
  replies: number;
  hot: number;
}

/**
 * Emails opened and clicked, out of the emails sent in the range that tracked it, scanners left out. A rate is null when
 * none did. Opens are an estimate: Apple Mail opens every email itself and some people block the pixel.
 */
export interface Engagement {
  opened: number;
  open_rate: number | null;
  clicked: number;
  click_rate: number | null;
}

export interface Analytics {
  from: string;
  to: string;
  previous_from: string;
  previous_to: string;
  timezone: string;
  interval: "day" | "week";
  totals: AnalyticsTotals;
  previous: AnalyticsTotals;
  series: AnalyticsPoint[];
  campaigns: ({
    segment_id: UUID | null;
    name: string;
    sent: number;
    contacted: number;
    replies: number;
    reply_rate: number | null;
    hot: number;
    bounced: number;
    bounce_rate: number | null;
    spend_micros: number;
    cost_per_hot_micros: number | null;
  } & Engagement)[];
  /** The A/B test angles of the campaigns. */
  angles?: ({
    variant_id: UUID;
    segment_id: UUID;
    name: string;
    campaign: string;
    sent: number;
    contacted: number;
    replies: number;
    reply_rate: number | null;
  } & Engagement)[];
  mailboxes: ({
    mailbox_id: UUID | null;
    email: string;
    sent: number;
    contacted: number;
    replies: number;
    reply_rate: number | null;
    hot: number;
    bounced: number;
    bounce_rate: number | null;
    bouncing: boolean;
  } & Engagement)[];
  /** Step 0 is the first email. The rate is out of the step's emails. */
  steps: ({ step: number; sent: number; replies: number; reply_rate: number | null } & Engagement)[];
  /** weekday 1 (Monday) to 7, hour 0 to 23, in the project's time zone. Empty cells are left out. */
  heatmap: { weekday: number; hour: number; sent: number; replies: number }[];
  /** null leads or replies are ones Splee doesn't record for the channel. */
  channels: {
    channel: "email" | "linkedin";
    sent: number;
    leads: number | null;
    replies: number | null;
    reply_rate: number | null;
  }[];
  /** By the language of the emails leads got, most leads first. The rate is by lead. */
  languages: { language: LanguageCode; name: string; sent: number; contacted: number; replies: number; reply_rate: number | null }[];
}

export interface SavedReply {
  id: UUID;
  project_id: UUID;
  title: string;
  body: string;
  created_at: Ts;
}

export interface Competitor {
  id: UUID;
  project_id: UUID;
  domain: string;
  name: string;
  note: string;
  created_at: Ts;
}

export type SegmentStatus = "draft" | "scaling" | "working" | "paused";

export interface Segment {
  id: UUID;
  project_id: UUID;
  name: string;
  description: string;
  icon: string;
  est_size: number;
  fit_score: number;
  status: SegmentStatus;
  targeting: Targeting;
  pain_points: string;
  angle: string;
  position: number;
  created_at: Ts;
  /** When the optimizer paused it. It never pauses a campaign twice, so resuming one sticks. */
  auto_paused_at: Ts | null;
  /** A/B test auto-pick: sends per variant before it keeps a clear winner. Null when it's off. */
  variant_pick_after: number | null;
  variant_winner_id: UUID | null;
  variant_picked_at: Ts | null;
  variant_pick_note: string;
  /** Whether its emails' links go through Splee to count clicks. On for new campaigns. */
  track_clicks: boolean;
  /** Whether its emails carry a pixel to count opens. Off for new campaigns, since it can hurt inbox placement. */
  track_opens: boolean;
  /** A personal page for each lead, written with the first email and linked from it. */
  lead_pages: boolean;
  /** What it writes in: English by default, one fixed language, or "lead" for each lead's own. */
  language: CampaignLanguage;
  /** When it was archived. An archived campaign is paused, and lists that add leads to a campaign leave it out. */
  archived_at: Ts | null;
  /** Its own cap on first emails and follow-ups a day, on top of the project's limit. Null leaves it to the project's. */
  daily_limit: number | null;
  /** Its own follow-ups instead of the project's. Null follows the project's. */
  follow_ups: FollowUp[] | null;
  /** Its own send days, 1 (Monday) to 7, and hours, in the project's time zone. All three null send in the project's. */
  send_days: number[] | null;
  send_start_hour: number | null;
  send_end_hour: number | null;
  /** When it starts by itself, as Start would. Starting or archiving it clears this. */
  start_at: Ts | null;
  /** When it pauses by itself, as Pause would. Pausing or archiving it clears this, and starting it doesn't. */
  pause_at: Ts | null;
  /** The mailboxes that send its first emails instead of the project's pick. Null sends from the project's. */
  mailbox_ids: UUID[] | null;
}

/** One angle of a campaign's A/B test. Its instructions go to the writer on top of the campaign brief. */
export interface Variant {
  id: UUID;
  segment_id: UUID;
  name: string;
  instructions: string;
  position: number;
  /** New leads skip a paused variant. Leads that already have it keep it. */
  paused_at: Ts | null;
  created_at: Ts;
}

/** Counted by lead: leads whose first email of this variant went out, and of those who replied, turned hot, bounced or unsubscribed. */
export interface VariantStats extends Variant {
  sent: number;
  replies: number;
  hot: number;
  bounced: number;
  unsubscribed: number;
}

/** GET /segments/{id}/variants. Variants are compared on hot rate, or reply rate while none has a hot lead. */
export interface AbTest {
  variants: VariantStats[];
  metric: "hot" | "reply";
  verdict: "too_few" | "unclear" | "winner";
  leader_id: UUID | null;
  /** The verdict in plain words. */
  note: string;
  pick_after: number | null;
  winner_id: UUID | null;
  picked_at: Ts | null;
  pick_note: string;
}

/** A first email's two texts, both kept whatever the mode. See backend my_copy.rs. */
export interface FirstEmail {
  mode: "instructions" | "my_copy";
  subject: string;
  body: string;
}

/** GET /segments/{id}/my-copy. With source "project", mode, subject and body are the project's. */
export interface CampaignCopy extends FirstEmail {
  campaign_id: UUID;
  project_id: UUID;
  source: "project" | "campaign";
  /** The campaign's angle, which the AI email is written from. */
  instructions: string;
  results: {
    my_copy: { sent: number; replies: number };
    ai: { sent: number; replies: number };
    note: string;
  };
}

/** GET /projects/{id}/my-copy. */
export interface ProjectCopy extends FirstEmail {
  project_id: UUID;
  instructions: string;
  campaign_ids: UUID[];
}

/** POST /segments/{id}/my-copy/preview: the text as each of the first 3 leads gets it. */
export interface CopyPreview {
  mode: FirstEmail["mode"];
  emails: {
    lead_id: UUID;
    lead_name: string;
    lead_company: string;
    /** "ai" for a lead that gets the AI email instead, with why in note. */
    gets: "my_copy" | "ai";
    subject: string;
    body: string;
    sender_name: string;
    note: string | null;
  }[];
}

/** Emails sent and the leads whose first reply came after one of them. See RepliesSection. */
export interface ReplyCounts {
  sent: number;
  replied: number;
}

/** One email of the sequence: step 0 is the first email, step n is follow-up n. */
export interface StepStats extends ReplyCounts {
  step: number;
}

/** One day of the week in the project's time zone, 1 for Monday to 7 for Sunday. */
export interface WeekdayStats extends ReplyCounts {
  weekday: number;
}

/** One hour of the day in the project's time zone, 0 to 23. */
export interface HourStats extends ReplyCounts {
  hour: number;
}

export interface SegmentWithStats extends Segment {
  companies: number;
  leads: number;
  sent: number;
  contacted: number;
  replies: number;
  /** Leads whose address bounced. */
  bounced: number;
  hot: number;
  spend_micros: number;
  cost_per_hot_micros: number | null;
}

/** The first thing holding a campaign, in the order a person would clear them. See backend/src/send_state.rs. */
export type SendStateName =
  | "archived"
  | "not_started"
  | "paused"
  | "project_paused"
  | "no_mailbox"
  | "awaiting_approval"
  | "nothing_queued"
  | "scheduled"
  | "monthly_cap_reached"
  | "daily_limit_reached"
  | "campaign_limit_reached"
  | "mailboxes_full"
  | "outside_hours"
  | "sending";

/** GET /segments/:id/send-state: whether the campaign sends now and, if not, what holds it. */
export interface SendState {
  campaign_id: string;
  state: SendStateName;
  sending_now: boolean;
  message: string;
  today: {
    sent: number;
    queued: number;
    drafts: number;
    project_sent: number;
    daily_email_limit: number;
    /** The campaign's own cap on `sent`, or null when only the project's limit applies. */
    campaign_limit: number | null;
    /** When its next email can go out, or null while it sends now or nothing is queued. */
    next_send_at: string | null;
  };
}

/** Why a lead or company scores what it does, the strongest first. "against" is what holds it down. */
export interface ScoreReason {
  text: string;
  kind: "fit" | "intent" | "against";
}

/** A 0-100 score: fit (0-50, how well the company matches the targeting) plus intent (0-50, what it did lately). */
export interface Scored {
  score: number;
  score_fit: number;
  score_intent: number;
  score_reasons: ScoreReason[];
  /** Null until the score worker first reaches it, a few minutes after it's added. */
  scored_at: Ts | null;
}

export interface Company extends Scored {
  id: UUID;
  project_id: UUID;
  segment_id: UUID | null;
  domain: string;
  name: string;
  description: string;
  city: string;
  country_code: string;
  employees: string;
  fit_score: number;
  fit_reason: string;
  source_url: string;
  status: "new" | "people_found" | "no_people" | "excluded";
  created_at: Ts;
}

export type LeadStatus =
  | "new"
  | "queued"
  | "contacted"
  | "replied"
  | "hot"
  | "meeting_booked"
  | "not_interested"
  | "bounced"
  | "unsubscribed"
  | "do_not_contact";

export interface Lead extends Scored {
  id: UUID;
  project_id: UUID;
  segment_id: UUID | null;
  company_id: UUID | null;
  full_name: string;
  first_name: string;
  last_name: string;
  title: string;
  email: string | null;
  email_status: "unknown" | "found" | "guessed" | "verified" | "invalid";
  linkedin_url: string;
  x_url: string;
  /** In E.164, like +447700900123, or "" for none. */
  phone: string;
  /** The finder that found the phone, like "RocketReach", or "" when it came some other way. */
  phone_source: string;
  company_name: string;
  company_domain: string | null;
  city: string;
  country_code: string;
  source: "agent" | "import" | "api" | "form" | "linkedin" | "google_maps" | "chat" | "referral";
  status: LeadStatus;
  personalization: { hook?: string; facts?: string[] };
  notes: string;
  remind_at: Ts | null;
  /** When the call they booked starts, if their scheduling tool said. */
  meeting_at: Ts | null;
  last_contacted_at: Ts | null;
  created_at: Ts;
  /** The campaign's A/B test variant, picked when its first email is written. */
  variant_id: UUID | null;
  /** How finding an address for a lead without one went. "" is never searched. */
  email_search: EmailSearch;
  /** The finder that found it, like "Hunter", or the pattern a guess followed, like "first.last". */
  email_source: string;
  email_search_note: string;
  /** Calls to paid finders and verifiers, and the credits they said they charged, null when none said. */
  email_search_lookups: number;
  email_search_credits: number | null;
  email_searched_at: Ts | null;
  /** The team member who works the lead. */
  owner_id: UUID | null;
  /** A code from LANGUAGES set on the lead, or "" to go by their country and their company's website. */
  language: string;
}

/** The lead's own language, as a campaign set to each lead's language picks it, and where it came from. */
export interface EffectiveLanguage {
  effective_language: LanguageCode;
  effective_language_source: LanguageSource;
}

export type EmailSearch = "" | "queued" | "found" | "guessed" | "catch_all" | "not_found" | "suppressed" | "duplicate" | "failed";

/** Leads waiting for an email search, and how many more the organization can search this hour. */
export interface EmailSearchProgress {
  queued: number;
  room: number;
  hourly: number;
}

export interface LeadRow extends Lead, EffectiveLanguage {
  segment_name: string | null;
  last_email_status: string | null;
  /** The watched roles that open posts at their company match, newest first. */
  hiring: string[];
  /** The owner's name, or their email when they have none. */
  owner_name: string | null;
  owner_email: string | null;
}

/** An email's opens, or its clicks on one link, scanners left out. */
export interface EmailEvent {
  email_id: UUID;
  kind: "open" | "click";
  /** The clicked link's host and path, like acme.com/pricing. */
  link: string | null;
  url: string | null;
  count: number;
  first_at: Ts;
  last_at: Ts;
}

export interface LeadDetail extends Lead, EffectiveLanguage {
  segment_name: string | null;
  company: Company | null;
  emails: EmailMessage[];
  /** Opens and clicks of their emails, oldest first. */
  email_events: EmailEvent[];
  /** Texts Splee wrote or sent them. Their answers are in emails, with a text channel. */
  texts: TextMessage[];
  /** Calls to them, open and made, oldest first. */
  calls: Call[];
  /** Sales meetings with them from Fireflies, Fathom, Gong, Zoom or tl;dv, oldest first. */
  meetings: Meeting[];
  hiring: JobPost[];
  /** Their company's funding and news from the last 90 days, newest first. */
  news: CompanySignal[];
  /** Their open deal, or else the one that closed last. */
  deal: Deal | null;
  /** The move that made them a lead here, when a job change did. */
  job_change: JobChangeFrom | null;
  owner_name: string | null;
  owner_email: string | null;
}

/** What someone on a job change watch list did with you at their old company: bought, booked a meeting or replied hot. */
export type Relationship = "won" | "booked" | "hot";

export interface JobChangeFrom {
  old_company: string;
  old_domain: string | null;
  old_lead_id: string | null;
  relationship: Relationship;
  seen_at: string;
}

export interface CompanyRow extends Company {
  hiring: string[];
  /** The tools its last tech scan found, in catalogue order. */
  tech: string[];
  /** Its leading funding or news signal from the last 90 days: the newest funding one, else the newest. */
  news: SignalBrief | null;
}

/** A tool Splee can spot on a company's site or DNS. `category` is one of `TechCatalogue.categories`' keys. */
export interface TechTool {
  name: string;
  category: string;
}

/** A tool the project looks for: "uses" is a good sign, "competitor" a tool its product could replace. */
export interface TechPick {
  tech: string;
  kind: "uses" | "competitor";
}

export interface TechCatalogue {
  catalogue: TechTool[];
  categories: { key: string; label: string }[];
  picks: TechPick[];
}

export interface JobPost {
  domain: string;
  title: string;
  url: string;
  excerpt: string;
}

export type SignalKind = "funding_filing" | "funding_post" | "launch" | "acquisition" | "expansion" | "leadership";

export interface SignalBrief {
  kind: SignalKind;
  title: string;
  /** US dollars sold, for SEC filings. */
  amount: number | null;
  offered: number | null;
  /** A date, like 2026-10-03. */
  happened_on: string;
  url: string;
  /** "Raised $12M (SEC filing, Oct 3)", the line scores and the email writer use. */
  headline: string;
}

/** A Form D filing from SEC EDGAR or a post on a company's own feed. `checked_at` is when its source last looked at the company. */
export interface CompanySignal extends SignalBrief {
  id: UUID;
  domain: string;
  company_id: UUID | null;
  company_name: string;
  leads: number;
  source: "sec" | "feed";
  industry: string;
  first_seen: Ts;
  checked_at: Ts | null;
}

export type EmailStatus =
  | "draft"
  | "approved"
  | "scheduled"
  | "sending"
  | "sent"
  | "failed"
  | "cancelled"
  | "received";

export type Classification = "hot" | "question" | "not_interested" | "ooo" | "unsubscribe" | "bounce" | "other";

export interface EmailMessage {
  id: UUID;
  project_id: UUID;
  lead_id: UUID;
  segment_id: UUID | null;
  mailbox_id: UUID | null;
  direction: "outbound" | "inbound";
  kind: "initial" | "follow_up" | "auto_reply" | "manual_reply" | "inbound";
  step: number;
  subject: string;
  body: string;
  status: EmailStatus;
  scheduled_for: Ts | null;
  sent_at: Ts | null;
  message_id: string | null;
  in_reply_to: string | null;
  from_email: string | null;
  to_email: string | null;
  classification: Classification | null;
  classification_reason: string;
  error: string;
  cost_micros: number;
  created_at: Ts;
  /** Inbound only: when you marked the reply as needing no answer. */
  handled_at: Ts | null;
  deferrals: number; // times the receiving server said to try again later
  /** The A/B test variant it was written for. Follow-ups keep the first email's. */
  variant_id: UUID | null;
  /** "sms" or "whatsapp" for a lead's answer to a text. */
  channel: "email" | TextChannel;
  /** The language Splee wrote it in, "" for English or an email it didn't write. */
  language: string;
  /** Who else a lead's reply went to, or who ours is copied to. Lowercase. */
  cc_emails: string[];
  /** Who approved it, once it was. */
  approved_via: "person" | "review_window" | null;
}

/** A file on an email, without its bytes. Download it from /attachments/:id when `stored`. */
export interface EmailAttachment {
  id: UUID;
  /** null for an upload no reply has taken yet. */
  message_id: UUID | null;
  filename: string;
  content_type: string;
  size_bytes: number;
  /** Shown in the email's body, like a signature's logo, rather than attached under it. */
  inline: boolean;
  /** false for a lead's file over 25 MB, which Splee lists but didn't keep. */
  stored: boolean;
  created_at: Ts;
}

/** An email in an inbox thread, with its files. */
export interface ThreadMessage extends EmailMessage {
  attachments: EmailAttachment[];
}

export type TextChannel = "sms" | "whatsapp";

/** A text Splee sends through the organization's Twilio account: a sequence step, or a reply typed in the inbox. */
export interface TextMessage {
  id: UUID;
  project_id: UUID;
  lead_id: UUID;
  segment_id: UUID | null;
  channel: TextChannel;
  /** "missed_call" is the text a lead who called gets when nobody answered. */
  kind: "sequence" | "reply" | "missed_call";
  step: number;
  to_number: string;
  /** For a WhatsApp template, its text with the lead's details filled in. */
  body: string;
  template_sid: string;
  template_vars: Record<string, string>;
  status: "draft" | "approved" | "sending" | "sent" | "delivered" | "failed" | "cancelled";
  due_at: Ts | null;
  sent_at: Ts | null;
  twilio_sid: string | null;
  error: string;
  created_at: Ts;
}

export type CallOutcome = "connected" | "voicemail" | "no_answer" | "wrong_number" | "not_interested" | "meeting_booked";

/** A call to a lead: an open call step of the sequence, or one someone made or logged. */
export interface Call {
  id: UUID;
  project_id: UUID;
  lead_id: UUID;
  segment_id: UUID | null;
  kind: "sequence" | "manual";
  step: number;
  /** What the call step says to talk about. */
  instructions: string;
  /** Who should make it. Null is anyone on the team. */
  owner_id: UUID | null;
  status: "open" | "done" | "skipped" | "cancelled";
  due_at: Ts;
  closed_at: Ts | null;
  /** Why it was skipped or cancelled, like "They replied". */
  cancel_reason: string;
  to_number: string;
  called_by: UUID | null;
  called_at: Ts | null;
  /** Twilio's word for how the lead's side ended, like completed, busy or no-answer. */
  call_status: string;
  duration_secs: number | null;
  /** Twilio's URL, or Aircall's page for it. Play it through /api/calls/{id}/recording. */
  recording_url: string;
  recording_secs: number | null;
  outcome: CallOutcome | null;
  notes: string;
  transcript: string;
  transcribed_at: Ts | null;
  summary: string;
  next_step: string;
  created_at: Ts;
  /** The call's id in Aircall, for one made or taken there. */
  aircall_id: number | null;
  /** The call's id in Dialpad, for one made or taken there. */
  dialpad_id: number | null;
  /** The call's id in JustCall, for one made or taken there. */
  justcall_id: number | null;
  /** A call the lead made to the team. */
  inbound: boolean;
  /** The follow-up email the agent drafted from the transcript, when someone talked with the lead. */
  follow_up_email_id: string | null;
}

export interface EmailRow extends EmailMessage {
  lead_name: string;
  lead_email: string | null;
  company_name: string;
  segment_name: string | null;
  project_name: string;
  variant_name: string | null;
  /** When a draft goes out on its own if nobody reviews it. null when it waits for a person. */
  sends_at: Ts | null;
}

export interface InboxThread {
  lead: LeadRow;
  last_message: EmailMessage;
  pending_auto_reply: boolean;
  classification: Classification | null;
  project_name: string;
}

export interface LinkedinMessage {
  id: UUID;
  lead_id: UUID;
  project_id: UUID;
  step: number;
  kind: "connect" | "message";
  body: string;
  status: "todo" | "done" | "skipped";
  /** When to send it: the connect note once written, each message a few days after the step before was sent. */
  due_at: Ts | null;
  done_at: Ts | null;
  created_at: Ts;
}

export interface Material {
  id: UUID;
  project_id: UUID;
  kind: "case_study" | "doc" | "faq" | "link" | "note";
  title: string;
  content: string;
  url: string;
  created_at: Ts;
}

export interface DnsCheck {
  ok: boolean;
  record?: string;
  detail?: string;
}

export interface Mailbox {
  id: UUID;
  org_id: UUID;
  email: string;
  from_name: string;
  /** Used instead of the project's in the emails Splee writes, when this mailbox sends them. Empty keeps the project's. */
  signature: string;
  /** Tried first by Check DNS, for a provider that signs with a selector of its own. Empty for none. */
  dkim_selector: string;
  smtp_host: string;
  smtp_port: number;
  smtp_security: "tls" | "starttls" | "none";
  smtp_username: string;
  imap_host: string;
  imap_port: number;
  imap_username: string;
  daily_limit: number;
  cost_per_email_micros: number;
  status: "active" | "paused" | "error";
  last_error: string;
  imap_last_uid: number;
  imap_uid_validity: number | null;
  dns: { mx?: DnsCheck; spf?: DnsCheck; dmarc?: DnsCheck; dkim?: DnsCheck; checked_at?: Ts };
  created_at: Ts;
  recheck_at: Ts | null;
  ramp_up: boolean;
  /** The least minutes between two emails it sends, 0 for none. Replies don't wait for it. */
  min_gap_minutes: number;
  /** Another of the org's mailboxes that replies go to, by Reply-To. Null for this one. */
  reply_to_mailbox_id: string | null;
  /** "2026-11-09", the UTC day it first sent. */
  first_sent_on: string | null;
  /** Trades warmup emails with the other warming mailboxes in this Splee. */
  warmup: boolean;
  /** The UTC day of its first warmup email. Turning warmup off clears it. */
  warmup_started_on: string | null;
  warmup_daily_cap: number;
  /** Campaign plus warmup emails a day, while warmup is on. */
  total_daily_limit: number;
  /** No campaign emails in the first 14 days of warmup, or while its warmup emails land in spam. */
  hold_until_warm: boolean;
}

/** A call booked on a booking page. */
export interface Booking {
  id: UUID;
  page_id: UUID;
  starts_at: Ts;
  ends_at: Ts;
  name: string;
  email: string;
  note: string;
  /** The guest's time zone, which their emails use. */
  timezone: string;
  sequence: number;
  cancelled_at: Ts | null;
  created_at: Ts;
}

/** GET /mailboxes/warmup: one of the org's mailboxes with warmup on, over the last 14 days. */
export interface WarmupHealth {
  mailbox_id: UUID;
  /** Day 1 is the day of its first warmup email. null before that. */
  day: number | null;
  sent_today: number;
  target_today: number;
  sent: number;
  received: number;
  /** Where its warmup emails landed, as the receiving mailboxes saw them. */
  inbox: number;
  spam: number;
  /** Whether another mailbox in this Splee is warming up to trade emails with. */
  has_peers: boolean;
}

/** GET /mailboxes/stats: distinct leads over the last 30 days. */
export interface MailboxStats {
  mailbox_id: UUID;
  email: string;
  emailed: number;
  bounced: number;
  replied: number;
}

export interface MailboxInput {
  email: string;
  from_name: string;
  /** Used instead of the project's in the emails Splee writes, when this mailbox sends them. Empty keeps the project's. */
  signature: string;
  /** Tried first by Check DNS, for a provider that signs with a selector of its own. Empty for none. */
  dkim_selector: string;
  smtp_host: string;
  smtp_port: number;
  smtp_security: "tls" | "starttls" | "none";
  smtp_username: string;
  smtp_password: string;
  imap_host: string;
  imap_port: number;
  imap_username: string;
  imap_password: string;
  daily_limit: number;
  cost_per_email_micros: number;
  ramp_up: boolean;
  min_gap_minutes: number;
  /** Only saved on edit. */
  reply_to_mailbox_id?: string | null;
  warmup: boolean;
  warmup_daily_cap: number;
  total_daily_limit: number;
  hold_until_warm: boolean;
  status?: "active" | "paused";
}

export interface Suppression {
  id: UUID;
  org_id: UUID;
  value: string;
  kind: "email" | "domain";
  reason: "unsubscribe" | "manual" | "bounce" | "customer";
  created_at: Ts;
}

/** A named do-not-contact list: emails for people, domains for companies. */
export interface SuppressionList {
  id: UUID;
  name: string;
  kind: "people" | "companies";
  /** null covers every project. */
  project_ids: UUID[] | null;
  created_by: UUID | null;
  created_at: Ts;
  entries: number;
}

/** A CSV column the list upload could read, with how many of its cells are emails or domains. */
/** A named list of company domains. It never stops an email. */
export interface DedupList {
  id: UUID;
  name: string;
  /** null covers every project. */
  project_ids: UUID[] | null;
  created_by: UUID | null;
  created_at: Ts;
  size: number;
}

export interface SuppressionListColumn {
  header: string;
  kind: SuppressionList["kind"] | null;
  values: number;
}

export interface Import {
  id: UUID;
  project_id: UUID;
  segment_id: UUID | null;
  filename: string;
  total: number;
  imported: number;
  skipped: number;
  errors: { row: number; error: string }[];
  created_at: Ts;
}

export type RunKind =
  | "explore"
  | "research_company"
  | "find_companies"
  | "find_people"
  | "write_emails"
  | "classify_reply"
  | "draft_reply"
  | "linkedin_sequence"
  | "segment_from_prompt"
  | "research_companies"
  | "playbook";

export interface AgentRun {
  id: UUID;
  project_id: UUID | null;
  org_id: UUID | null;
  kind: RunKind;
  input: Record<string, unknown>;
  status: "queued" | "running" | "succeeded" | "failed" | "cancelled";
  step: number;
  output: Record<string, unknown>;
  error: string;
  cost_usd: number;
  created_at: Ts;
  started_at: Ts | null;
  finished_at: Ts | null;
}

export interface AgentEvent {
  id: number;
  run_id: UUID;
  step: number;
  kind: "phase" | "log" | "tool" | "done" | "error";
  message: string;
  data: Record<string, unknown>;
  created_at: Ts;
}

export interface Paginated<T> {
  items: T[];
  total: number;
}

export type StageKind = "open" | "won" | "lost";

/** Keep in sync with deals::Stage in backend/src/deals.rs. */
export interface DealStage {
  id: UUID;
  name: string;
  kind: StageKind;
  position: number;
  /** 0 to 100. Weights an open stage's deals in the forecast. */
  probability: number;
  /** Where hot replies open a deal ("hot") or booked meetings move it ("booked"). */
  auto: "hot" | "booked" | null;
  /** Every deal in the stage, however long ago it closed. */
  deals: number;
}

/** Keep in sync with deals::Deal in backend/src/deals.rs. */
export interface Deal {
  id: UUID;
  project_id: UUID;
  project_name: string;
  lead_id: UUID;
  lead_name: string;
  lead_email: string | null;
  lead_title: string;
  company_name: string;
  company_domain: string | null;
  stage_id: UUID;
  stage: string;
  status: StageKind;
  /** In the currency's main unit, like 1200.5 for $1,200.50. */
  value: number;
  currency: string;
  /** YYYY-MM-DD. */
  close_date: string | null;
  /** The lead's owner. Setting it on the deal assigns the lead. */
  owner_id: UUID | null;
  owner_name: string | null;
  notes: string;
  lost_reason: string;
  /** A payment provider when the lead's first payment made the deal. */
  source: "manual" | "hot_reply" | "booking" | "api" | PaymentProvider;
  /** The provider of the lead's first payment, on a won deal it won. */
  paid_through: PaymentProvider | null;
  stage_changed_at: Ts;
  closed_at: Ts | null;
  created_at: Ts;
  /** The lead's latest sales meeting and the agent's summary of it. */
  meeting_id: UUID | null;
  meeting_title: string | null;
  meeting_at: Ts | null;
  meeting_summary: string | null;
  /** The latest email either way, call or stage change. */
  last_touch_at: Ts;
  nudge: DealNudge | null;
  /** How far the close plan got, when it has steps. */
  plan: { done: number; total: number } | null;
  health: DealHealth | null;
  /** A rating is being written now, the first one included. */
  health_writing: boolean;
  /** Once it's won or lost, the agent's review of why. */
  review: DealReview | null;
  /** The agent's latest finished MEDDICC scorecard on an open deal. */
  qualification: { items: QualificationItem[]; confirmed: number; created_at: Ts } | null;
  /** A scorecard is being written now, the first one included. */
  qualification_writing: boolean;
}

/** One MEDDICC element. `evidence` is empty when unknown, and `ask` is empty when confirmed. */
export interface QualificationItem {
  key: string;
  status: "confirmed" | "partial" | "unknown";
  evidence: string;
  ask: string;
}

/** Why the agent thinks a closed deal was won or lost. `reason` is null until it's written, and `writing` says one is on its way. */
export interface DealReview {
  reason: string | null;
  story: string;
  turning_point: string;
  competitor: string;
  lesson: string;
  created_at: Ts;
  writing: boolean;
}

/** The agent's latest finished read on an open deal. */
export interface DealHealth {
  health: "on_track" | "at_risk" | "stalled";
  likelihood: number;
  why: string;
  next_step: string;
  created_at: Ts;
}

/** A nudge the agent drafted while the deal was quiet. A done one without an email was skipped, and `why` says why. */
export interface DealNudge {
  id: UUID;
  why: string;
  created_at: Ts;
  email_id: UUID | null;
  email_status: EmailStatus | null;
  subject: string | null;
  body: string | null;
  status: "writing" | "done" | "failed";
}

/** GET /today: what's waiting on you across the organization's projects. A part's `total` counts past the few listed. */
export interface Today {
  replies: TodayPart<{
    lead_id: UUID;
    project_id: UUID;
    project_name: string;
    name: string;
    company: string;
    classification: Classification | null;
    snippet: string;
    at: Ts;
  }>;
  /** Drafts waiting for approval, by project and kind. Everyone's, since approving is the team's job. */
  approvals: { project_id: UUID; project_name: string; kind: EmailRow["kind"]; count: number }[];
  calls: TodayPart<{ id: UUID; lead_id: UUID; project_id: UUID; name: string; company: string; due_at: Ts }>;
  meetings: TodayPart<{ lead_id: UUID; project_id: UUID; name: string; company: string; meeting_at: Ts; brief: boolean }>;
  quiet: TodayPart<{
    deal_id: UUID;
    lead_id: UUID;
    project_id: UUID;
    name: string;
    company: string;
    stage: string;
    value_cents: number;
    currency: string;
    last_touch_at: Ts;
    nudge_ready: boolean;
  }>;
  /** Practice calls a 1:1 prep assigned to you, on deals still open, until one's scored. */
  practice: TodayPart<PracticeAssignment>;
  /** Your own reminders on leads, due in the next 12 hours or overdue, until you mark them done. */
  reminders: TodayPart<{ id: UUID; lead_id: UUID; project_id: UUID; name: string; company: string; note: string; due_at: Ts }>;
}

export interface TodayPart<T> {
  total: number;
  items: T[];
}

/** In the order the integrations page offers them. Keep in sync with Provider in backend/src/meetings/mod.rs. */
export const MEETING_PROVIDERS = ["fireflies", "fathom", "gong", "zoom", "tldv"] as const;
export type MeetingProvider = (typeof MEETING_PROVIDERS)[number];
/** A sales meeting with a lead and the agent's notes on it. GET /leads/:id/meetings. */
export interface Meeting {
  id: UUID;
  project_id: UUID;
  lead_id: UUID;
  provider: MeetingProvider;
  external_id: string;
  /** The Splee booking it was. */
  booking_id: UUID | null;
  title: string;
  started_at: Ts;
  duration_secs: number | null;
  /** Their side of the call. */
  attendees: { name: string; email: string }[];
  /** The recorder's own summary, or empty. */
  provider_summary: string;
  recording_url: string;
  summary: string;
  next_steps: string[];
  follow_up_email_id: UUID | null;
  /** Draft until someone approves the follow-up. */
  follow_up_status: EmailMessage["status"] | null;
  suggested_stage_id: UUID | null;
  suggested_stage: string | null;
  stage_reason: string;
  stage_status: "none" | "pending" | "accepted" | "dismissed";
  summarized_at: Ts | null;
  transcript_chars: number;
  created_at: Ts;
}

/** In the order the integrations page offers them. Keep in sync with Provider in backend/src/payments/mod.rs. */
export const PAYMENT_PROVIDERS = ["stripe", "paddle", "lemonsqueezy"] as const;
export type PaymentProvider = (typeof PAYMENT_PROVIDERS)[number];
/** The lead fields an import's columns can fill, as the backend's import takes them. */
export const LEAD_IMPORT_FIELDS: { key: string; label: string }[] = [
  { key: "email", label: "Email" },
  { key: "full_name", label: "Full name" },
  { key: "first_name", label: "First name" },
  { key: "last_name", label: "Last name" },
  { key: "title", label: "Job title" },
  { key: "company_name", label: "Company" },
  { key: "company_domain", label: "Company domain" },
  { key: "linkedin_url", label: "LinkedIn URL" },
  { key: "city", label: "City" },
  { key: "country_code", label: "Country code" },
  { key: "phone", label: "Phone" },
  { key: "language", label: "Language" },
  { key: "hook", label: "Hook" },
  { key: "facts", label: "Facts" },
  { key: "notes", label: "Notes" },
  { key: "email_subject", label: "Email subject" },
  { key: "email_body", label: "Email body" },
];

export interface DealAmounts {
  currency: string;
  open: number;
  weighted: number;
  won_this_month: number;
}

export interface Pipeline {
  /** What new deals are priced in. */
  currency: string;
  stages: DealStage[];
  /** Every open deal, and those that closed in the last 90 days. */
  deals: Deal[];
  forecast: {
    /** One row per currency, the organization's own first. */
    amounts: DealAmounts[];
    /** Won and lost in the last 90 days. */
    won: number;
    lost: number;
    win_rate: number | null;
  };
}

/** A question the agent answers about every company, a column on the Companies page's Research view. */
export interface ResearchQuestion {
  id: string;
  project_id: string;
  /** The column name. */
  label: string;
  question: string;
  answer_type: "yes_no" | "text";
  /** The email writer may use the answers. */
  use_in_emails: boolean;
  position: number;
  created_at: string;
}

/** A queued answer whose run stopped comes back as failed. */
export type ResearchStatus = "queued" | "answered" | "unknown" | "failed";

export interface ResearchAnswer {
  question_id: string;
  domain: string;
  status: ResearchStatus;
  /** "yes" or "no" for a yes or no question, else a short answer. Empty unless answered. */
  answer: string;
  evidence: string;
  source_url: string;
  updated_at: string;
}

export interface ResearchRow {
  id: string;
  domain: string;
  name: string;
  score: number;
  score_fit: number;
  score_intent: number;
  status: Company["status"];
  segment_name: string | null;
  /** By question id. */
  answers: Record<string, ResearchAnswer>;
}

export interface ResearchGrid {
  questions: ResearchQuestion[];
  items: ResearchRow[];
  total: number;
  /** Answers being researched across the project. */
  researching: number;
}

export interface ResearchStarted {
  companies: number;
  answers: number;
  /** Companies past the 200 a request can queue. */
  more: number;
  runs: number;
  /** What a company cost on average in the project's research runs so far. */
  cost_per_company_micros: number | null;
}

export type PlayTrigger = "funding" | "news" | "hiring" | "visit" | "job_change" | "score";
export type PlayAction = "add_to_campaign" | "write_email" | "notify";

/** A "when this happens, do that" rule the project runs every 5 minutes. */
export interface Play {
  id: string;
  project_id: string;
  name: string;
  trigger: PlayTrigger;
  action: PlayAction;
  segment_id: string | null;
  segment_name: string | null;
  min_score: number;
  daily_cap: number;
  enabled: boolean;
  checked_at: string;
  created_at: string;
  fired_today: number;
  fired_month: number;
}

/** A check on whether a customer might leave. See backend/src/agent/churn.rs. */
export interface ChurnRisk {
  id: UUID;
  deal_id: UUID;
  lead_id: UUID;
  lead_name: string;
  company_name: string;
  owner_name: string | null;
  value_cents: number;
  currency: string;
  won_at: string | null;
  /** The warning signs that started it, or empty when someone asked. */
  signal: string;
  risk: "high" | "medium" | "low" | null;
  why: string;
  /** What the team should do. */
  play: string;
  /** Why there's no email for a risk, when there isn't one. */
  note: string;
  skipped: string;
  email_id: UUID | null;
  email_subject: string | null;
  email_body: string | null;
  email_status: EmailMessage["status"] | null;
  status: "writing" | "done" | "skipped" | "failed";
  created_at: string;
}

/** A won deal on the Customers page. See backend/src/routes/customers.rs. */
export interface Customer {
  deal_id: UUID;
  lead_id: UUID;
  lead_name: string;
  company_name: string;
  company_domain: string | null;
  owner_name: string | null;
  value_cents: number;
  currency: string;
  won_at: string | null;
  /** Paid in the last 12 months in the deal's currency, refunds taken off. */
  revenue_cents: number;
  last_paid_at: string | null;
  last_contact_at: string | null;
  /** From the latest check on whether they might leave. */
  risk: ChurnRisk["risk"];
  risk_why: string | null;
  /** The opening behind an expansion draft waiting to be sent. */
  growth: string | null;
  /** Whether the referral ask went out. */
  asked: boolean;
  page_views: number;
  referred: number;
}

/** A practice call on an open deal, with the agent playing the buyer. See backend/src/agent/practice.rs. */
export interface PracticeSession {
  id: UUID;
  deal_id: UUID;
  scenario: "next_call" | "pricing" | "competitor";
  /** Only name, title and company until it's scored. */
  persona: {
    name: string;
    title: string;
    company: string;
    situation?: string;
    cares_about?: string[];
    objections?: string[];
    agrees_if?: string;
  } | null;
  turns: { who: "buyer" | "rep"; text: string }[];
  ended: boolean;
  score: {
    score: number;
    summary: string;
    went_well: string[];
    try_next: string[];
    moments: { you_said: string; try: string }[];
    /** How they did on the skill, when they practiced an assignment. */
    skill?: string;
  } | null;
  user_name: string | null;
  status: "preparing" | "thinking" | "scoring" | "live" | "ended" | "scored" | "failed";
  error: string | null;
  created_at: string;
}

/** A practice call a 1:1 prep assigned, with the latest scored session, else the latest started. See ASSIGNED in backend/src/agent/practice.rs. */
export interface PracticeAssignment {
  id: UUID;
  deal_id: UUID;
  project_id: UUID;
  lead_id: UUID;
  lead_name: string;
  company: string;
  scenario: PracticeSession["scenario"];
  skill: string;
  drill: string;
  /** The score that passes it, for a ramp's. A 1:1's is done once it's scored. */
  pass_score: number | null;
  ramp_id: UUID | null;
  assigned_by: string | null;
  created_at: Ts;
  /** Whether the deal is still open, so it can be practiced. */
  open: boolean;
  session_id: UUID | null;
  score: NonNullable<PracticeSession["score"]> | null;
}

/** A teammate's ramp plan, written from the project's playbook. See backend/src/agent/ramp.rs. */
export interface RampPlan {
  summary: string;
  weeks: {
    title: string;
    goal: string;
    steps: string[];
    practice: { deal_id: UUID; company: string; scenario: PracticeSession["scenario"]; skill: string; drill: string }[];
  }[];
}

export interface Ramp {
  id: UUID;
  user_id: UUID;
  name: string;
  plan: RampPlan | null;
  requested_by: string | null;
  created_at: Ts;
  status: "ready" | "writing" | "failed";
  error: string | null;
  practice: PracticeAssignment[];
}

/** A project's sales playbook. See backend/src/agent/playbook.rs. */
export interface Playbook {
  summary: string;
  fit: string[];
  avoid: string[];
  pitch: string;
  discovery: { question: string; why: string }[];
  objections: { they_say: string; we_say: string }[];
  competitors: { name: string; win_by: string }[];
  emails: { lesson: string; example: string }[];
  winning: string[];
  pitfalls: string[];
}

export interface PlaybookSources {
  won: number;
  lost: number;
  battlecards: number;
  campaigns: number;
  calls: number;
  emails: number;
  profile: boolean;
}

export interface PlaybookView {
  latest: {
    id: UUID;
    playbook: Playbook | null;
    sources: PlaybookSources;
    created_at: Ts;
    status: "ready" | "writing" | "failed";
    error: string | null;
  } | null;
  available: PlaybookSources;
  min_sources: number;
}
