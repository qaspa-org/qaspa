import React from 'react';
import { Button, Dialog as Root } from 'tamagui';
import type { DialogProps } from './types';

export function Dialog({ open, onOpenChange, triggerLabel, title, children }: DialogProps) {
  return <Root modal open={open} onOpenChange={onOpenChange}>
    <Root.Trigger asChild><Button>{triggerLabel}</Button></Root.Trigger>
    <Root.FocusScope loop trapped focusOnIdle={false}><Root.Portal><Root.Overlay /><Root.Content><Root.Title>{title}</Root.Title>
      <Root.Description>Демонстрация интерфейса без платежей.</Root.Description>
      {children}<Root.Close aria-label="Закрыть" asChild><Button>Закрыть</Button></Root.Close>
    </Root.Content></Root.Portal></Root.FocusScope>
  </Root>;
}
