import {
  BarChart3,
  BookMarked,
  BookOpen,
  Bot,
  Building2,
  ChartLine,
  CalendarClock,
  EyeOff,
  FileText,
  Gauge,
  Inbox,
  Layers,
  UserPlus,
  Mail,
  MessageSquareReply,
  MessageSquareText,
  Radio,
  Repeat,
  Server,
  ShieldBan,
  Swords,
  Target,
  Upload,
  Users,
  type LucideIcon,
} from "lucide-react";
import { qs } from "@/lib/api";

/** The count beside a nav link: an endpoint answering `{total}`, and what it counts, for screen readers. */
export interface NavCount {
  path: string;
  what: string;
}

export interface NavItem {
  label: string;
  href: (projectId: string) => string;
  icon: LucideIcon;
  count?: (projectId: string) => NavCount;
}

/** Inbox threads in "Needs reply", so a new reply shows from any page. */
export const needsReply = (projectId?: string): NavCount => ({
  path: `/inbox${qs({ project_id: projectId, filter: "needs_reply", per_page: 1 })}`,
  what: "need a reply",
});

export const projectNav: { title: string; items: NavItem[] }[] = [
  {
    title: "Outreach",
    items: [
      { label: "Overview", href: (p) => `/app/p/${p}`, icon: BarChart3 },
      { label: "Analytics", href: (p) => `/app/p/${p}/analytics`, icon: ChartLine },
      { label: "Campaigns", href: (p) => `/app/p/${p}/segments`, icon: Layers },
      { label: "Companies", href: (p) => `/app/p/${p}/companies`, icon: Building2 },
      { label: "Leads", href: (p) => `/app/p/${p}/leads`, icon: Users },
      { label: "Emails", href: (p) => `/app/p/${p}/emails`, icon: Mail },
      { label: "Inbox", href: (p) => `/app/p/${p}/inbox`, icon: Inbox, count: needsReply },
      { label: "LinkedIn", href: (p) => `/app/p/${p}/linkedin-sequence`, icon: UserPlus },
      { label: "Playbook", href: (p) => `/app/p/${p}/playbook`, icon: BookMarked },
      { label: "Import", href: (p) => `/app/p/${p}/import`, icon: Upload },
      { label: "Agent runs", href: (p) => `/app/p/${p}/runs`, icon: Bot },
    ],
  },
  {
    title: "Agent settings",
    items: [
      { label: "Targeting", href: (p) => `/app/p/${p}/targeting`, icon: Target },
      { label: "Competitors", href: (p) => `/app/p/${p}/competitors`, icon: Swords },
      { label: "Daily limit", href: (p) => `/app/p/${p}/daily-limit`, icon: Gauge },
      { label: "Schedule", href: (p) => `/app/p/${p}/schedule`, icon: CalendarClock },
      { label: "Email templates", href: (p) => `/app/p/${p}/email-templates`, icon: FileText },
      { label: "Follow-ups", href: (p) => `/app/p/${p}/follow-ups`, icon: Repeat },
      { label: "Auto-replies", href: (p) => `/app/p/${p}/auto-replies`, icon: MessageSquareReply },
      { label: "Saved replies", href: (p) => `/app/p/${p}/saved-replies`, icon: MessageSquareText },
      { label: "Materials", href: (p) => `/app/p/${p}/materials`, icon: BookOpen },
      { label: "Channels", href: (p) => `/app/p/${p}/channels`, icon: Radio },
    ],
  },
];

export const orgNav: { label: string; href: string; icon: LucideIcon }[] = [
  { label: "Mailboxes", href: "/app/domains", icon: Server },
  { label: "Do-not-contact", href: "/app/dedup", icon: ShieldBan },
  { label: "Hidden companies", href: "/app/hidden-companies", icon: EyeOff },
];
