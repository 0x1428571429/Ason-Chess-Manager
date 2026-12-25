import { RULES, ruleName } from '../../lib/rules';

/** The rule table, without the case numbers: the same in About and on the website. */
export function RuleTable({ say }: { say: (key: string) => string }) {
  return (
    <table aria-label={say('abRules')}>
      <thead><tr><th>{say('abClause')}</th><th>{say('abContent')}</th><th>{say('abEffective')}</th></tr></thead>
      <tbody>
        {RULES.map((row) => (
          <tr key={row.id} data-rule={row.id}>
            <td><bdi>{row.clause}</bdi></td>
            <td>{say(ruleName(row))}{row.supported === false && <> ({say('abNotYet')})</>}</td>
            <td>{row.effective ?? say('abUnverified')}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
