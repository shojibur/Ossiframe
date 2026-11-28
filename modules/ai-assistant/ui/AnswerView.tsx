// Plain text only: nothing here renders HTML or markdown. Model output is untrusted data.
import { useState } from "react";
import type { AiAnswer } from "@ossiframe/client";
import { Code, icons } from "@ossiframe/ui";

const { ChevronDown, ChevronRight } = icons;

function Block({ title, text }: { title: string; text: string }) {
  return (
    <section className="flex flex-col gap-1">
      <h3 className="text-body font-semibold text-fg">{title}</h3>
      <p className="text-body break-words whitespace-pre-wrap text-fg">{text.trim() === "" ? "None." : text}</p>
    </section>
  );
}

function SubHeading({ children }: { children: string }) {
  return <h4 className="text-label font-semibold text-fg">{children}</h4>;
}

export function AnswerView({ answer }: { answer: AiAnswer }) {
  const [open, setOpen] = useState(false);
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <div className="flex flex-col gap-3">
      {answer.sections ? (
        <>
          <Block title="Evidence" text={answer.sections.evidence} />
          <Block title="Possible causes" text={answer.sections.causes} />
          <Block title="Recommendations" text={answer.sections.recommendations} />
        </>
      ) : (
        <p className="text-body break-words whitespace-pre-wrap text-fg">{answer.text}</p>
      )}
      {answer.stopped && <p className="text-label text-warn">Stopped: {answer.stopped}</p>}
      <p className="text-label text-fg-muted">
        Tokens: {answer.usage.input} in, {answer.usage.output} out. AI output can be wrong. Review commands before running
        them; Ossiframe does not run them.
      </p>
      <div className="flex flex-col gap-2 border-t border-border pt-2">
        <button
          type="button"
          aria-expanded={open}
          onClick={() => setOpen((o) => !o)}
          className="inline-flex w-fit items-center gap-1 rounded-sm text-label font-medium text-fg-muted hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus"
        >
          <Chevron aria-hidden size={14} />
          Evidence sources and data sent
        </button>
        {open && (
          <div className="flex flex-col gap-3">
            <div className="flex flex-col gap-1">
              <SubHeading>Checks the AI asked for</SubHeading>
              {answer.toolsUsed.length === 0 ? (
                <p className="text-label text-fg-muted">None.</p>
              ) : (
                <ul className="list-disc pl-5 text-label text-fg">
                  {answer.toolsUsed.map((t, i) => (
                    <li key={i}>
                      {t.name}: {t.ok ? "ok" : "failed"}
                    </li>
                  ))}
                </ul>
              )}
            </div>
            <div className="flex flex-col gap-1">
              <SubHeading>Data sent</SubHeading>
              {answer.dataSent.length === 0 ? (
                <p className="text-label text-fg-muted">Nothing recorded.</p>
              ) : (
                answer.dataSent.map((d, i) => (
                  <Code key={i} maxHeight={192}>
                    {d}
                  </Code>
                ))
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
