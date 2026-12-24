import React from 'react';
import { Dialog as ArkDialog } from '@ark-ui/react/dialog';
import { Portal } from '@ark-ui/react/portal';
import type { DialogProps } from './types';

export function Dialog({ open, onOpenChange, triggerLabel, title, children }: DialogProps) {
  return <ArkDialog.Root open={open} onOpenChange={(details) => onOpenChange(details.open)} lazyMount unmountOnExit>
    <ArkDialog.Trigger className="ui-button">{triggerLabel}</ArkDialog.Trigger>
    <Portal><ArkDialog.Backdrop className="ui-backdrop" /><ArkDialog.Positioner className="ui-dialog-positioner">
      <ArkDialog.Content className="ui-dialog">
        <ArkDialog.Title>{title}</ArkDialog.Title>
        <ArkDialog.Description>Демонстрация интерфейса без платежей.</ArkDialog.Description>
        {children}<ArkDialog.CloseTrigger className="ui-button">Закрыть</ArkDialog.CloseTrigger>
      </ArkDialog.Content>
    </ArkDialog.Positioner></Portal>
  </ArkDialog.Root>;
}
