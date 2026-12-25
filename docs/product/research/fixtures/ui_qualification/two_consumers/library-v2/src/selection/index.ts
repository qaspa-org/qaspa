/** Framework-independent selection behavior for synthetic product experiments. */
export type Choice = { readonly id: string; readonly label: string; readonly disabled?: boolean };
export type Selection = { readonly value: string | null; readonly draft: string | null; readonly open: boolean };
export const initialSelection = (value: string | null): Selection => ({ value, draft: value, open: false });
export function openSelection(state: Selection): Selection { return { ...state, draft: state.value, open: true }; }
export function highlight(state: Selection, id: string, choices: readonly Choice[]): Selection {
  return state.open && choices.some(choice => choice.id === id && !choice.disabled) ? { ...state, draft: id } : state;
}
export function cancelSelection(state: Selection): Selection { return { ...state, draft: state.value, open: false }; }
export function confirmSelection(state: Selection, choices: readonly Choice[]): { state: Selection; changed: boolean } {
  const valid = state.open && state.draft !== null && choices.some(choice => choice.id === state.draft && !choice.disabled);
  const changed = valid && state.value !== state.draft;
  return { state: { value: changed ? state.draft : state.value, draft: changed ? state.draft : state.value, open: false }, changed };
}
