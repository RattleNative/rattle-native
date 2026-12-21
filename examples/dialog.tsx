import { App, Row, signal, theme } from "@rattlenative/core";
import {
  Badge, Button, Card, CardDescription, CardTitle, Checkbox, Dialog, DialogClose,
  DialogContent, DialogDescription, DialogTitle, DialogTrigger, Input,
} from "@rattlenative/ui";

const workspace = signal("Design studio");
const notify = signal(1);
const previews = signal(0);

theme({
  canvas: { bg: "#E2E8F0" },
  marker: { bg: "#0F766E" },
  title: { size: 22, weight: "bold", border: "#DBE3ED" },
});

export default (
  <App title="Workspace" className="bg-background text-foreground rounded-3xl p-6 gap-4">
    <Card>
      <CardTitle key="title">{workspace.value}</CardTitle>
      <CardDescription>Changes apply immediately to this session.</CardDescription>
      <Row className="gap-2">
        <Dialog key="settings">
          <DialogTrigger>Preferences</DialogTrigger>
          <DialogContent>
            <DialogTitle>Workspace preferences</DialogTitle>
            <DialogDescription>Choose a display name and notification settings.</DialogDescription>
            <Row className="gap-2">
              <Input key="name" bind={workspace} placeholder="Workspace name" />
              <Button key="clear" variant="outline" className="w-20" onClick={() => workspace.clear()}>Clear</Button>
            </Row>
            <Checkbox key="notify" bind={notify}>Send a weekly summary</Checkbox>
            <Row className="gap-2">
              <DialogClose key="close">Close</DialogClose>
              <DialogClose key="preview" variant="primary" onClick={() => previews.add(1)}>Preview</DialogClose>
            </Row>
          </DialogContent>
        </Dialog>
        <Badge key="count" variant="secondary" className="p-2.5">Previews · {previews.value}</Badge>
      </Row>
    </Card>
  </App>
);
