import { FIELDS, type Form, type Tournament } from './api';

export type Described = Pick<Tournament, 'name' | 'info' | 'office'> & { cancelled?: boolean };

/** The public page, which carries the form in the link's fragment. */
export const FORM_PAGE = 'https://0x1428571429.github.io/Ason-Chess-Manager/register.html';

/** The `open-pairing.form` a page or an app fills in. Only what differs from the
 *  usual goes in, to keep the QR code easy to scan. */
export function formSpec(t: Described, form: Form) {
  const { startDate, city, timeControl, organizer, prizes } = t.info;
  const some = <T extends object>(o: T) => Object.fromEntries(Object.entries(o).filter(([, v]) => v));
  return {
    format: 'open-pairing.form', version: 1, name: t.name,
    info: some({ startDate, city, timeControl, organizer, prizes }),
    ...(t.cancelled ? { cancelled: true } : {}),
    // S33: a guardian is told how a minor's name will show on the results site.
    ...(t.office?.online?.number || t.office?.online?.minorInitials ? { minorName: t.office.online.minorInitials ? 'initials' : 'full' } : {}),
    fields: Object.fromEntries(Object.entries(form.fields).filter(([f, v]) => FIELDS[f as keyof typeof FIELDS] !== v)),
    questions: form.questions.filter((q) => q.label.trim()),
    ...some({ fee: form.fee, deadline: form.deadline, payLink: form.payLink, payNote: form.payNote, venue: form.venue, mapLink: form.mapLink }),
  };
}

/** base64url rather than percent-escapes: under half the length for CJK text. */
export function fragment(t: Described, form: Form) {
  const bytes = new TextEncoder().encode(JSON.stringify(formSpec(t, form)));
  return `#f=${btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '')}`;
}
