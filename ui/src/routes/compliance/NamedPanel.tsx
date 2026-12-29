// The panel that a cell of a row the config names itself opens: each rule
// that reaches the repository, worst first, with its sentence, its state and
// the version of its standard that the repository pins.
import type { ComplianceDocument } from "@crumbkit/compliance-headless/document";
import { type NamedRow, namedPanel } from "@crumbkit/compliance-headless/named";
import { cellWord, shortName } from "@crumbkit/compliance-headless/words";
import { PanelCard, summaryLine } from "./PanelCard.tsx";
import { StateMark } from "./parts.tsx";

/** The panel of `row` for `repository`, the column at `index`. */
export function NamedPanel({
  document,
  row,
  index,
  repository,
  onClose,
}: {
  readonly document: ComplianceDocument;
  readonly row: NamedRow;
  readonly index: number;
  readonly repository: string;
  readonly onClose: () => void;
}) {
  const { state, deciding, members } = namedPanel(document, row, index);
  return (
    <PanelCard
      title={row.title}
      repository={repository}
      word={cellWord(state, null)}
      summary={summaryLine(false, members.length, deciding, shortName(repository), state)}
      onClose={onClose}
    >
      <div>
        {members.map((member) => (
          <div key={member.id} className="cs-mem">
            <div className="cs-row cs-between">
              <span className="cs-mono cs-small">{member.id}</span>
              <StateMark word={member.word} />
            </div>
            <p>{member.sentence}</p>
            <span className={member.state === "failing" ? "cs-val cs-bad" : "cs-val"}>
              {member.detail}
            </span>
          </div>
        ))}
      </div>
    </PanelCard>
  );
}
