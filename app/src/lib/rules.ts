/** S24: the rules the program follows and which edition of each. The table is
 *  crates/core/data/fide-compliance.json; change it before the code. */
import data from '../../../crates/core/data/fide-compliance.json';

export interface Rule {
  id: string; clause: string; specs: string[]; cases: string[];
  /** When the edition checked came into force; null where the handbook gave none. */
  effective: string | null; url: string | null;
  /** False where the program does not do this yet. */
  supported?: boolean;
}

export const CHECKED: string = data.checked;
export const RULES: Rule[] = data.rows;
export const ruleName = (row: Rule) => `abR_${row.id}`;
