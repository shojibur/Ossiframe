// Plain text only: nothing here renders HTML or markdown. Model output is untrusted data.
import { useState } from "react";
import type { AiAnswer } from "@ossiframe/client";

function Section({ title, text }: { title: string; text: string }) {
  return (
    <section>
      <h4 className="text-xs font-semibold text-slate-500 uppercase dark:text-slate-400">{title}</h4>
      <p className="mt-1 text-sm break-words whitespace-pre-wrap">{text.trim() === "" ? "None." : text}</p>
    </section>
  );
}

export function AnswerView({ answer }: { answer: AiAnswer }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="flex flex-col gap-3 rounded-lg border border-slate-200 p-3 dark:border-slate-800">
      {answer.sections ? (
        <>
          <Section title="Evidence" text={answer.sections.evidence} />
          <Section title="Possible causes" text={answer.sections.causes} />
          <Section title="Recommendations" text={answer.sections.recommendations} />
        </>
      ) : (
        <p className="text-sm break-words whitespace-pre-wrap">{answer.text}</p>
      )}
      {answer.stopped && <p className="text-xs text-amber-800 dark:text-amber-300">Stopped: {answer.stopped}</p>}
      <p className="text-xs text-slate-500">
        Tokens: {answer.usage.input} in, {answer.usage.output} out. AI output can be wrong. Review commands before running
        them; Ossiframe does not run them.
      </p>
      <div>
        <button
          type="button"
          aria-expanded={open}
          onClick={() => setOpen((o) => !o)}
          className="text-xs font-medium text-sky-700 hover:underline dark:text-sky-400"
        >
          {open ? "Hide" : "Show"} evidence sources and data sent
        </button>
        {open && (
          <div className="mt-2 flex flex-col gap-2">
            <div>
              <h4 className="text-xs font-semibold text-slate-500 uppercase dark:text-slate-400">Checks the AI asked for</h4>
              {answer.toolsUsed.length === 0 ? (
                <p className="mt-1 text-xs text-slate-500">None.</p>
              ) : (
                <ul className="mt-1 list-disc pl-5 text-xs">
                  {answer.toolsUsed.map((t, i) => (
                    <li key={i}>
                      {t.name}: {t.ok ? "ok" : "failed"}
                    </li>
                  ))}
                </ul>
              )}
            </div>
            <div>
              <h4 className="text-xs font-semibold text-slate-500 uppercase dark:text-slate-400">Data sent</h4>
              {answer.dataSent.length === 0 ? (
                <p className="mt-1 text-xs text-slate-500">Nothing recorded.</p>
              ) : (
                answer.dataSent.map((d, i) => (
                  <pre
                    key={i}
                    className="mt-1 max-h-48 overflow-auto rounded border border-slate-200 bg-slate-50 p-2 font-mono text-xs break-all whitespace-pre-wrap dark:border-slate-800 dark:bg-slate-900"
                  >
                    {d}
                  </pre>
                ))
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
