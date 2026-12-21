import { App, Row, signal, theme, computed } from "@rattlenative/core";
import {
  Badge, Card, CardDescription, CardTitle, Select, SelectTrigger, SelectValue,
  SelectContent, SelectItem, DropdownMenu, DropdownMenuTrigger, DropdownMenuContent,
  DropdownMenuItem, DropdownMenuSeparator,
} from "@rattlenative/ui";

const minutes = signal(25);
const sessions = signal(2);
const total = computed(() => minutes.value * sessions.value);

theme({
  canvas: { bg: "#E2E8F0" },
  marker: { bg: "#0F766E" },
  title: { size: 22, weight: "bold", border: "#DBE3ED" },
});

export default (
  <App title="Focus planner" className="bg-background text-foreground rounded-3xl p-6 gap-4">
    <Card>
      <CardTitle>Session length</CardTitle>
      <CardDescription>Plan a block of uninterrupted work.</CardDescription>
      <Row className="gap-3">
        <Select key="duration" bind={minutes}>
          <SelectTrigger><SelectValue placeholder="Choose a duration" /></SelectTrigger>
          <SelectContent>
            <SelectItem value={15}>15 minutes</SelectItem>
            <SelectItem value={25}>25 minutes</SelectItem>
            <SelectItem value={45}>45 minutes</SelectItem>
          </SelectContent>
        </Select>
        <DropdownMenu key="actions">
          <DropdownMenuTrigger>Manage sessions</DropdownMenuTrigger>
          <DropdownMenuContent>
            <DropdownMenuItem key="add" onSelect={() => sessions.add(1)}>Add one session</DropdownMenuItem>
            <DropdownMenuItem key="pair" onSelect={() => sessions.add(2)}>Add two sessions</DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem key="reset" className="text-destructive" onSelect={() => sessions.set(0)}>Clear schedule</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </Row>
    </Card>
    <Card>
      <Row className="items-center">
        <CardTitle>Today's plan</CardTitle>
        <Badge key="count" variant="secondary" className="w-28">{sessions.value} sessions</Badge>
      </Row>
      <CardDescription key="total">{total.value} minutes of focus time</CardDescription>
    </Card>
  </App>
);
