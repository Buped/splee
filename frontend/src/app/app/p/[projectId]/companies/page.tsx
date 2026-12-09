"use client";

import { use, useState } from "react";
import { PageBody, PageHeader } from "@/components/app/page-header";
import { CompaniesTable } from "@/components/app/work/companies-table";
import { ResearchView } from "@/components/app/work/research";
import { Tabs } from "@/components/ui/misc";

const COMPANIES = "Every company in your campaigns, with what the agent found about it.";

const RESEARCH = "Ask the agent a question about every company, like \"Do they sell to hospitals?\". It answers from each company's website, with the page that shows it.";

export default function CompaniesPage({ params, searchParams }: PageProps<"/app/p/[projectId]/companies">) {
  const { projectId } = use(params);
  const { tab: linked } = use(searchParams);
  const [research, setResearch] = useState(linked === "research");
  return (
    <>
      <PageHeader title="Companies" description={research ? RESEARCH : COMPANIES} />
      <PageBody>
        <div className="mb-4">
          <Tabs
            value={research ? "research" : "companies"}
            onChange={(v) => setResearch(v === "research")}
            options={[
              { value: "companies", label: "Companies" },
              { value: "research", label: "Research" },
            ]}
          />
        </div>
        {research ? <ResearchView projectId={projectId} /> : <CompaniesTable projectId={projectId} />}
      </PageBody>
    </>
  );
}
