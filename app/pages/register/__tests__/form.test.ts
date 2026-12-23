// The expected values were produced by the page as it was before React: the pay
// code and the columns must not move, the organizer's program matches on them.
import { describe, expect, test } from 'bun:test';
import { USUAL, fromFragment, mapLinks, payCode, toCsv, toPlayer } from '../form';

describe('registration form', () => {
  test('pay codes', () => {
    expect(payCode('周末赛|王小明|2015-03-02|+86 138')).toBe('OPHO6L7');
    expect(payCode('Open|Li, Wei|2014-01-01|a@b.c')).toBe('OP118TC');
  });

  test('the CSV a player sends', () => {
    const spec = { ...USUAL, name: '周末赛', fee: '100', questions: [{ label: 'T-shirt', options: [], required: false }] };
    const player = toPlayer({ last: '王', first: '小明', club: '=cmd', contact: '+86 138', birth: '2015-03-02', sex: 'm', federation: 'chn', q0: 'M; "big"' }, spec);
    expect(toCsv(player)).toBe(
      'name,rating,fide id,title,federation,birth,sex,club,contact,answers,reference,form\n' +
      `王小明,,,,CHN,2015-03-02,m,'=cmd,'+86 138,"{""T-shirt"":""M; \\""big\\""""}",OPHO6L7,1`,
    );
  });

  test('latin names are written family first', () => {
    expect(toPlayer({ last: 'Li', first: 'Wei' }, USUAL).name).toBe('Li, Wei');
  });

  test('the form in the link', () => {
    const form = { format: 'open-pairing.form', name: '公开赛', fields: { club: 'required' }, questions: [], info: {} };
    const hash = `#f=${Buffer.from(JSON.stringify(form)).toString('base64url')}`;
    expect(fromFragment(hash).name).toBe('公开赛');
    expect(fromFragment(hash).fields).toEqual({ ...USUAL.fields, club: 'required' });
    expect(fromFragment('#f=nonsense')).toBe(USUAL);
  });

  test('only https links become links', () => {
    expect(mapLinks('', false, 'javascript:alert(1)', 'Map')).toEqual([]);
    expect(mapLinks('Hall', true, 'https://maps.example/x', 'Map').map(([name]) => name)).toEqual(['Map', '高德地图', '百度地图', 'Apple Maps', 'Google Maps']);
  });
});
