"use client";

import { use } from "react";
import { HIDE_OVER_THREAD, PageBody, PageHeader, ScreenPage } from "@/components/app/page-header";
import { InboxView } from "@/components/app/work/inbox-view";

export default function ProjectInboxPage({ params, searchParams }: PageProps<"/app/p/[projectId]/inbox">) {
  const { projectId } = use(params);
  const { lead } = use(searchParams);
  return (
    <ScreenPage>
      <PageHeader title="Inbox" description="Replies are classified automatically. Hot leads and questions get a reply draft." className={HIDE_OVER_THREAD} />
      <PageBody className="flex min-h-0 flex-1 flex-col gap-4">
        <InboxView projectId={projectId} initialLead={typeof lead === "string" ? lead : undefined} />
      </PageBody>
    </ScreenPage>
  );
}
