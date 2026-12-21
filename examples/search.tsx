import { App, Row, signal, theme } from "@rattlenative/core";
import {
  Badge, Card, CardTitle, CardDescription, Command, CommandTrigger,
  CommandContent, CommandInput, CommandEmpty, CommandItem, Combobox,
  ComboboxTrigger, ComboboxContent, ComboboxInput, ComboboxEmpty, ComboboxItem,
} from "@rattlenative/ui";

const project = signal(20);
const tasks = signal(3);

theme({
  canvas: { bg: "#E2E8F0" },
  marker: { bg: "#0F766E" },
  title: { size: 22, weight: "bold", border: "#DBE3ED" },
});

export default (
  <App title="Project desk" className="bg-background text-foreground rounded-3xl p-6 gap-4">
    <Card>
      <CardTitle>Active project</CardTitle>
      <CardDescription>Type a name to narrow the list.</CardDescription>
      <Combobox key="project" bind={project}>
        <ComboboxTrigger placeholder="Choose a project" />
        <ComboboxContent>
          <ComboboxInput placeholder="Search projects…" />
          <ComboboxEmpty>No matching projects</ComboboxEmpty>
          <ComboboxItem value={10}>Brand refresh</ComboboxItem>
          <ComboboxItem value={20}>Design system</ComboboxItem>
          <ComboboxItem value={40}>Mobile design</ComboboxItem>
          <ComboboxItem value={70}>Release notes</ComboboxItem>
          <ComboboxItem value={90}>台北工作室</ComboboxItem>
        </ComboboxContent>
      </Combobox>
    </Card>
    <Card>
      <Row className="items-center">
        <CardTitle>Task queue</CardTitle>
        <Badge key="count" variant="secondary" className="w-28">{tasks.value} queued</Badge>
      </Row>
      <CardDescription>Use Ctrl+K to find a queue action.</CardDescription>
      <Command key="palette">
        <CommandTrigger>Quick actions</CommandTrigger>
        <CommandContent>
          <CommandInput placeholder="Search actions…" />
          <CommandEmpty>No matching actions</CommandEmpty>
          <CommandItem key="one" onSelect={() => tasks.add(1)}>Add one task</CommandItem>
          <CommandItem key="pair" onSelect={() => tasks.add(2)}>Add two tasks</CommandItem>
          <CommandItem key="batch" onSelect={() => tasks.add(5)}>Add five tasks</CommandItem>
          <CommandItem key="clear" className="text-destructive" onSelect={() => tasks.set(0)}>Clear task queue</CommandItem>
        </CommandContent>
      </Command>
    </Card>
  </App>
);
