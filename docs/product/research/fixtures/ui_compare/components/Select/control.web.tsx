// Bundle-size control only: not a functional or accessible Select implementation.
import React from 'react';
import type { SelectProps } from './types';
export function Select({ label, value, options }: SelectProps) {
  return <div className="ui-field"><span className="ui-label">{label}</span><div className="ui-trigger">{options.find(x => x.value === value)?.label}</div></div>;
}
