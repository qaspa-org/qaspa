// Research fixture: Base UI 1.10.0 generated rules copied to base-global.web.css.
// They must be checked again for every version and supported component.
import React from 'react';
import { CSPProvider } from '@base-ui/react/csp-provider';
import './base-global.web.css';
export function PlatformProvider({ children }: { children: React.ReactNode }) {
  return <CSPProvider disableStyleElements>{children}</CSPProvider>;
}
