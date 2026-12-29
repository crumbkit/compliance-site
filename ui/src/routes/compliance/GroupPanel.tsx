// The panel a joined row's cell opens beside the matrix (artboard 71): each
// member rule that reaches the repository, failing first, with its
// requirement in full, its state and its value, then the members that do
// not reach it. A member suite shows its title and the sentence the Failing
// or Stale list gives it, and another repository's suite is no member that
// fails to reach this one (artboard 77). Another cell replaces its content,
// and the matrix stays usable. A row that the config names itself has its
// own panel.
import {
  CELL_STATES_WORST_FIRST,
  type Cell,
  type ComplianceDocument,
} from "@crumbkit/compliance-headless/document";
import { memberDetail, notReaching } from "@crumbkit/compliance-headless/joined";
import type { MatrixRow } from "@crumbkit/compliance-headless/matrix";
import { suiteTitle } from "@crumbkit/compliance-headless/repository";
import {
  cellWord,
  requirementPhrase,
  rowName,
  shortName,
} from "@crumbkit/compliance-headless/words";
import { NamedPanel } from "./NamedPanel.tsx";
import { PanelCard, summaryLine } from "./PanelCard.tsx";
import { PhraseText, repositoryHash, StateMark } from "./parts.tsx";

/** A member's words in the panel: a suite's title, or a rule's requirement in full, or its name when it has none. */
function MemberName({
  document,
  member,
  repository,
}: {
  readonly document: ComplianceDocument;
  readonly member: MatrixRow["rows"][number];
  readonly repository: string;
}) {
  if (member.section === "suite") return <>{suiteTitle(member.id, repository)}</>;
  if (member.requirement === null) return <>{rowName(member, document.repositories)}</>;
  return <PhraseText phrase={requirementPhrase(member.requirement)} />;
}

/** The panel of `row`'s cell in `repository`, the column at `index`. */
export function GroupPanel({
  document,
  row,
  index,
  repository,
  onClose,
}: {
  readonly document: ComplianceDocument;
  readonly row: MatrixRow;
  readonly index: number;
  readonly repository: string;
  readonly onClose: () => void;
}) {
  if (row.named !== null) {
    return (
      <NamedPanel
        document={document}
        row={row.named}
        index={index}
        repository={repository}
        onClose={onClose}
      />
    );
  }
  const joined = row.joined;
  const cell = joined?.cells[index];
  const matrixCell = row.cells[index];
  if (joined === null || cell === undefined || matrixCell === undefined) return null;
  const short = shortName(repository);
  const rank = (state: Cell["state"]) => CELL_STATES_WORST_FIRST.indexOf(state);
  const reaching = row.rows
    .filter((member) => cell.reaching.includes(member.id))
    .flatMap((member) => {
      const own = member.cells[index];
      return own === undefined ? [] : [{ member, own }];
    })
    .sort(
      (a, b) => rank(a.own.state) - rank(b.own.state) || a.member.id.localeCompare(b.member.id),
    );
  const away = notReaching(document, joined, index);
  const written = cell.state === "written";
  const summary = summaryLine(written, reaching.length, cell.deciding.length, short, cell.state);
  return (
    <PanelCard
      title={joined.title}
      repository={repository}
      word={matrixCell.word}
      summary={summary}
      onClose={onClose}
    >
      <div>
        {reaching.map(({ member, own }) => {
          const value = memberDetail(member, own);
          const owed = member.kind === "obligation";
          return (
            <div key={member.id} className="cs-mem">
              <div className="cs-row cs-between">
                <span className="cs-mono cs-small">{member.id}</span>
                <StateMark word={cellWord(own.state, own.code)} />
              </div>
              <p>
                {owed ? <span className="cs-owed">owed </span> : null}
                <MemberName document={document} member={member} repository={repository} />
              </p>
              {value === null ? null : (
                <span className={own.state === "failing" ? "cs-val cs-bad" : "cs-val"}>
                  {value}
                </span>
              )}
            </div>
          );
        })}
      </div>
      {away.length === 0 ? null : (
        <div className="cs-cap">
          {away.length === 1 ? "1 member does" : `${away.length} members do`} not reach {repository}
          :{" "}
          {away.map((id, at) => (
            <span key={id}>
              {at === 0 ? "" : ", "}
              <span className="cs-mono">{id.replace(/^\/rules\//, "")}</span>
            </span>
          ))}
          .
        </div>
      )}
      <div className="cs-row">
        <a className="cs-btn" href={repositoryHash(repository)}>
          Open {repository}'s page
        </a>
      </div>
    </PanelCard>
  );
}
