export type SelectOption = { value: string; label: string; disabled?: boolean };
export type SelectProps = {
  label: string;
  value: string;
  options: readonly SelectOption[];
  onChange: (value: string) => void;
  disabled?: boolean;
  error?: string;
};
