// The control panel and the screen window are two windows of one app.
export interface Control { paused: boolean; skip: number }

export function loadControl(): Control {
  try {
    return { paused: false, skip: 0, ...JSON.parse(localStorage.getItem('showControl') ?? '{}') as Partial<Control> };
  } catch {
    return { paused: false, skip: 0 };
  }
}

export function saveControl(c: Control): Control {
  localStorage.setItem('showControl', JSON.stringify(c));
  return c;
}
