import { App, Row, computed, signal, theme } from "@rattlenative/core";
import {
  Badge, Card, CardTitle, CardDescription, Dialog, DialogTrigger, DialogTitle, DialogDescription,
  DialogContent, DialogClose, Select, SelectTrigger, SelectValue, SelectContent, SelectItem,
  DropdownMenu, DropdownMenuTrigger, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator,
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
      <CardTitle>Today's plan</CardTitle>
      <CardDescription key="summary">{sessions.value} sessions · {total.value} minutes of focus time</CardDescription>
      <Dialog key="plan">
        <DialogTrigger>Edit schedule</DialogTrigger>
        <DialogContent>
          <DialogTitle>Session settings</DialogTitle>
          <DialogDescription>Changes apply to today's plan immediately.</DialogDescription>
          <Row className="gap-3">
            <Select key="duration" bind={minutes}>
              <SelectTrigger><SelectValue placeholder="Duration" /></SelectTrigger>
              <SelectContent>
                <SelectItem value={15}>15 minutes</SelectItem>
                <SelectItem value={25}>25 minutes</SelectItem>
                <SelectItem value={45}>45 minutes</SelectItem>
              </SelectContent>
            </Select>
            <DropdownMenu key="actions">
              <DropdownMenuTrigger>Sessions</DropdownMenuTrigger>
              <DropdownMenuContent>
                <DropdownMenuItem key="add" onSelect={() => sessions.add(1)}>Add one session</DropdownMenuItem>
                <DropdownMenuItem key="pair" onSelect={() => sessions.add(2)}>Add two sessions</DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem key="reset" className="text-destructive" onSelect={() => sessions.set(0)}>Clear schedule</DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </Row>
          <Badge key="total" variant="secondary" className="p-2.5">{sessions.value} × {minutes.value} min · {total.value} min total</Badge>
          <DialogClose key="done">Done</DialogClose>
        </DialogContent>
      </Dialog>
    </Card>
  </App>
);
