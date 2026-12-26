import React from 'react';
import { Dialog as BaseDialog } from '@base-ui/react/dialog';
import type { DialogProps } from './types';

export function Dialog({ open, onOpenChange, triggerLabel, title, children }: DialogProps) {
  return <BaseDialog.Root open={open} onOpenChange={onOpenChange}>
    <BaseDialog.Trigger className="ui-button">{triggerLabel}</BaseDialog.Trigger>
    <BaseDialog.Portal><BaseDialog.Backdrop className="ui-backdrop" />
      <BaseDialog.Popup className="ui-dialog">
        <BaseDialog.Title>{title}</BaseDialog.Title>
        <BaseDialog.Description>UI demo without payments.</BaseDialog.Description>
        {children}<BaseDialog.Close className="ui-button">Close</BaseDialog.Close>
      </BaseDialog.Popup>
    </BaseDialog.Portal>
  </BaseDialog.Root>;
}
