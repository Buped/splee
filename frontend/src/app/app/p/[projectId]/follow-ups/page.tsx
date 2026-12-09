"use client";

import { AddStepButtons, delayProblem, FollowUpSteps, MAX_STEPS } from "@/components/app/settings/follow-up-steps";
import { ProjectSettingsPage, Section } from "@/components/app/settings/layout";
import { RepliesSection } from "@/components/app/settings/replies-section";
import { Switch } from "@/components/ui/form";
import type { FollowUp, StepStats } from "@/lib/types";

export default function FollowUpsPage() {
  return (
    <ProjectSettingsPage
      title="Follow-ups"
      description="If a lead doesn't reply, the agent writes a short follow-up in the same email thread. A reply of any kind stops the sequence."
      problem={(s) => delayProblem(s.follow_ups)}
    >
      {(s, update) => {
        const steps = s.follow_ups;
        const set = (next: FollowUp[]) => update({ follow_ups: next });

        return (
          <>
            <Section
              title="Sequence"
              description={`Up to ${MAX_STEPS} follow-ups. Each delay counts from the step before. Every campaign follows these unless it has its own, set on its page.`}
              actions={
                steps.length > 0 && (
                  <div className="flex flex-wrap gap-2">
                    <AddStepButtons steps={steps} onChange={set} />
                  </div>
                )
              }
            >
              <FollowUpSteps steps={steps} onChange={set} />
              {/* A line above, so it reads as a setting for the whole sequence rather than part of the last step. */}
              <div className="mt-5 flex items-start justify-between gap-4 border-t border-border pt-5">
                <div className="text-sm">
                  <p className="font-medium">Stop the whole company on a reply</p>
                  <p className="mt-0.5 text-muted-foreground">
                    When a lead replies, your other leads at their company get nothing more from the sequence, including a first email. Out-of-office
                    replies don&apos;t count.
                  </p>
                </div>
                <Switch
                  checked={s.stop_company_on_reply}
                  onChange={(on) => update({ stop_company_on_reply: on })}
                  label="Stop the whole company on a reply"
                />
              </div>
            </Section>
            <RepliesSection<StepStats>
              stat="steps"
              title="Replies by step"
              column="Email"
              label={(r) => (r.step === 0 ? "First email" : `Follow-up ${r.step}`)}
            />
          </>
        );
      }}
    </ProjectSettingsPage>
  );
}
