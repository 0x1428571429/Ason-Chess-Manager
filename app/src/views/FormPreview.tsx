import type { Form } from '../lib/api';
import { fragment, type Described } from '../lib/formLink';
import type { Language } from '../lib/i18n';

/** The very page players get, so the preview cannot drift from it. */
export function FormPreview({ tournament, form, language, title }: { tournament: Described; form: Form; language: Language; title: string }) {
  const src = `register.html?preview&lang=${language}${fragment(tournament, form)}`;
  return <iframe key={src} className="form-preview" title={title} src={src} />;
}
