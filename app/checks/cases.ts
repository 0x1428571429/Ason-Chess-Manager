// Which cases of the specs have no automated test named after them and no entry
// in tests/manual. A case counts when a test's title, or a Rust test function's
// name, carries its number; it says nothing about whether the test passes.
//
//   bun run cases            a line a spec
//   bun run cases S04 S12    every number of those specs that is not covered
import { cases, covered } from './covered';

const asked = process.argv.slice(2);
const total = { all: 0, auto: 0, manual: 0 };
for (const [spec, { detail, earlier }] of Object.entries(cases)) {
  if (asked.length && !asked.includes(spec)) continue;
  const all = [...detail, ...earlier];
  const auto = all.filter((id) => covered.auto.has(`${spec} ${id}`));
  const manual = all.filter((id) => !auto.includes(id) && covered.manual.has(`${spec} ${id}`));
  const missing = all.filter((id) => !auto.includes(id) && !manual.includes(id));
  total.all += all.length;
  total.auto += auto.length;
  total.manual += manual.length;
  const newly = missing.filter((id) => detail.includes(id)).length;
  console.log(`${spec}: ${all.length} cases, ${auto.length} automated, ${manual.length} manual, ${missing.length} without either (${newly} of them in 测试明细)`);
  if (asked.length) console.log(`  ${missing.join(' ')}`);
}
console.log(`all: ${total.all} cases, ${total.auto} automated, ${total.manual} manual, ${total.all - total.auto - total.manual} without either`);
