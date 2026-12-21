// Editable component styles. The TSX frontend resolves these at build time.
import { styled } from "@rattlenative/core";

export const Button = styled("Button", {
  base: "rounded-lg text-sm font-semibold",
  variant: {
    default: "bg-primary text-primary-foreground hover:bg-primary-hover",
    secondary: "bg-secondary text-secondary-foreground hover:bg-secondary-hover",
    outline: "bg-card text-card-foreground border-input hover:bg-muted",
    destructive: "bg-destructive text-destructive-foreground hover:bg-destructive-hover",
  },
  size: {
    default: "p-2.5",
    sm: "p-2 text-xs",
    lg: "p-3 text-base",
  },
});

export const Card = styled("Column", {
  base: "bg-card text-card-foreground border-border rounded-2xl p-5 gap-3",
});

export const CardTitle = styled("Text", {
  base: "text-card-foreground text-lg font-semibold",
});

export const CardDescription = styled("Text", {
  base: "text-muted-foreground text-sm",
});

export const Badge = styled("Text", {
  base: "text-xs font-semibold text-center rounded-lg p-1",
  variant: {
    default: "bg-primary text-primary-foreground",
    secondary: "bg-secondary text-secondary-foreground",
    outline: "bg-card text-card-foreground border-input",
    destructive: "bg-destructive text-destructive-foreground",
  },
});

export const Input = styled("Input", {
  base: "bg-card text-card-foreground border-input rounded-lg text-sm p-2.5",
});

export const Checkbox = styled("Checkbox", {
  base: "accent-primary text-card-foreground text-sm font-medium rounded-lg",
});

export const Progress = styled("Progress", {
  base: "bg-muted text-primary rounded-lg h-2",
});

export const Dialog = styled("Dialog", {
  base: "rounded-lg text-sm font-semibold p-2.5",
  variant: {
    default: "bg-primary text-primary-foreground hover:bg-primary-hover",
    destructive: "bg-destructive text-destructive-foreground hover:bg-destructive-hover",
  },
});

export const Popover = styled("Popover", {
  base: "rounded-lg text-sm font-medium p-2.5 bg-card text-card-foreground border-input hover:bg-muted",
});

export const Select = styled("Select", {
  base: "rounded-lg text-sm font-medium p-2.5 bg-card text-card-foreground border-input hover:bg-muted",
});

export const Tooltip = styled("Tooltip", {
  base: "rounded-lg text-sm font-semibold p-2.5 bg-secondary text-secondary-foreground hover:bg-secondary-hover",
});

export const DialogTrigger = styled("DialogTrigger", {
  base: "font-semibold",
});

export const DialogContent = styled("DialogContent", {
  base: "bg-card text-card-foreground border-border rounded-2xl p-6 gap-3",
});

export const DialogTitle = styled("DialogTitle", {
  base: "text-card-foreground text-xl font-semibold",
});

export const DialogDescription = styled("DialogDescription", {
  base: "text-muted-foreground text-sm",
});

export const DialogClose = styled("DialogClose", {
  base: "rounded-lg text-sm font-semibold p-2.5",
  variant: {
    default: "bg-card text-card-foreground border-input hover:bg-muted",
    primary: "bg-primary text-primary-foreground hover:bg-primary-hover",
  },
});

export const DropdownMenu = styled("DropdownMenu", {
  base: "rounded-lg text-sm font-semibold p-2.5 bg-primary text-primary-foreground hover:bg-primary-hover",
});

export const Combobox = styled("Combobox", {
  base: "rounded-lg text-sm font-medium p-2.5 bg-card text-card-foreground border-input hover:bg-muted",
});

export const Command = styled("Command", {
  base: "rounded-lg text-sm font-semibold p-2.5 bg-primary text-primary-foreground hover:bg-primary-hover",
});

export {
  DataTable,
  CommandTrigger, CommandContent, CommandInput, CommandEmpty, CommandItem,
  ComboboxTrigger, ComboboxContent, ComboboxInput, ComboboxEmpty, ComboboxItem,
  SelectTrigger, SelectValue, SelectContent, SelectItem,
  DropdownMenuTrigger, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator,
} from "@rattlenative/core";
