"use client";

import { use, useState } from "react";
import { Upload } from "lucide-react";
import { PageBody, PageHeader } from "@/components/app/page-header";
import { LeadModal } from "@/components/app/work/lead-modal";
import { LeadsView } from "@/components/app/work/leads-view";
import { LinkButton } from "@/components/ui/button";

export default function LeadsPage({ params, searchParams }: PageProps<"/app/p/[projectId]/leads">) {
  const { projectId } = use(params);
  const { lead: linkedLead } = use(searchParams);
  const [openLead, setOpenLead] = useState(typeof linkedLead === "string" ? linkedLead : null);
  return (
    <>
      <PageHeader
        title="Leads"
        description="Decision makers the agent found, plus everyone you imported."
        actions={
          <LinkButton href={`/app/p/${projectId}/import`} variant="outline">
            <Upload className="size-4" /> Import CSV
          </LinkButton>
        }
      />
      <PageBody>
        <LeadsView projectId={projectId} />
        <LeadModal leadId={openLead} onClose={() => setOpenLead(null)} />
      </PageBody>
    </>
  );
}
