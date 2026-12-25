// Bundle-size control only: deliberately does not implement modal behavior.
import React from 'react';
import type { DialogProps } from './types';
export function Dialog({ triggerLabel }: DialogProps) { return <button className="ui-button">{triggerLabel}</button>; }
