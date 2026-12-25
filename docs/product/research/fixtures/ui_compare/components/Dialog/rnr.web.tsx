import React from 'react';
import { Pressable, Text } from 'react-native';
import { Dialog as Root, DialogContent, DialogDescription, DialogTitle, DialogTrigger, DialogClose } from '@/registry/uniwind/components/ui/dialog';
import type { DialogProps } from './types';

export function Dialog({ open, onOpenChange, triggerLabel, title, children }: DialogProps) {
  return <Root open={open} onOpenChange={onOpenChange}>
    <DialogTrigger asChild><Pressable role="button"><Text>{triggerLabel}</Text></Pressable></DialogTrigger>
    <DialogContent><DialogTitle>{title}</DialogTitle><DialogDescription>Демонстрация интерфейса без платежей.</DialogDescription>
      {children}<DialogClose asChild><Pressable role="button"><Text>Закрыть</Text></Pressable></DialogClose>
    </DialogContent>
  </Root>;
}
