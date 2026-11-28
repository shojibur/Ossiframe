import { ApprovalLayout, KeyValue, Mono, type ApprovalSection } from "@ossiframe/ui";
import type { PlanDto } from "@ossiframe/client";
import { Bullets, mb } from "./parts";

const muted = "text-fg-muted";

/**
 * Final review before anything changes on the server. Every value shown here comes from
 * the plan the backend returned. Approving sends only the plan id and digest.
 */
export function ApproveDialog({
  dto,
  busy,
  onCancel,
  onApprove,
}: {
  dto: PlanDto;
  busy: boolean;
  onCancel: () => void;
  onApprove: () => void;
}) {
  const { plan } = dto;
  const t = plan.target;
  const toInstall = plan.packages.map((p) => p.name);

  const sections: ApprovalSection[] = [
    {
      title: "Target",
      children: (
        <KeyValue
          rows={[
            ["Target server", `${t.name} (${t.user}@${t.host}:${t.port})`],
            ["Pinned host key (SHA-256)", <Mono key="hk">{t.hostKeySha256}</Mono>],
            ["Operating system", plan.os],
            ["Selected components", plan.components.join(", ") || "none"],
            ["Already installed", plan.alreadyPresent.join(", ") || "none"],
          ]}
        />
      ),
    },
    {
      title: `Packages to install (${toInstall.length})`,
      children: toInstall.length ? (
        <p className="font-mono text-label break-words">{toInstall.join(" ")}</p>
      ) : (
        <p className={muted}>None. The operation only checks what is installed.</p>
      ),
    },
    {
      title: "Expected service changes",
      children: plan.services.length ? <Bullets items={plan.services.map((s) => `${s.unit}: ${s.effect}`)} /> : <p className={muted}>None listed.</p>,
    },
    {
      title: "Privileges",
      children: plan.privileges.length === 0 ? <p className={muted}>No command runs as root.</p> : <Bullets items={plan.privileges} />,
    },
    {
      title: "Resources",
      children: (
        <p>
          About {mb(plan.resources.diskMbNeeded)} of disk, at least {mb(plan.resources.memMbMin)} of memory.
        </p>
      ),
    },
    {
      title: "Recovery limits",
      children: (
        <>
          {/* The plan's own limitations already state: no rollback, APT dependencies and maintainer
              scripts, services starting. They are shown once. A plan without packages runs no APT. */}
          {plan.limitations.length ? (
            <Bullets items={plan.limitations} />
          ) : (
            <p className={muted}>No packages are installed, so there is nothing to roll back.</p>
          )}
          <p className={muted}>If something fails or the outcome is unknown, you inspect the server and decide what to do next.</p>
        </>
      ),
    },
    {
      title: "What your approval covers",
      children: (
        <p className={muted}>
          Your approval applies to exactly this plan. Its digest and plan id are under Technical details below. The digest does not
          protect against a compromised frontend.
        </p>
      ),
    },
  ];

  return (
    <ApprovalLayout
      open
      onOpenChange={(o) => !o && !busy && onCancel()}
      title="Approve this plan"
      description="Approving starts changes on the server. Review each part first."
      sections={sections}
      technicalDetails={
        <>
          <span className={muted}>Plan digest (SHA-256)</span>
          <Mono>{dto.digest}</Mono>
          <span className={muted}>Plan id</span>
          <Mono>{dto.planId}</Mono>
        </>
      }
      approveLabel="Approve and start"
      busyLabel="Starting…"
      busy={busy}
      onApprove={onApprove}
    />
  );
}
