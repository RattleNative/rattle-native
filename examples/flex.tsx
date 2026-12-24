import { App, Row, Screen, navigate, signal } from "@rattlenative/core";
import { Badge, Button, Card, CardDescription, CardTitle, Input } from "@rattlenative/ui";

const note = signal("");

export default (
  <App title="Travel journal" className="bg-background">
    <Card key="journal">
      <Screen name="draft">
        <Row className="items-center gap-2">
          <CardTitle className="flex-1 text-left truncate">Field notes</CardTitle>
          <Badge key="status" className="w-20 shrink-0 p-2" variant="secondary">Draft</Badge>
        </Row>
        <Input key="note" bind={note} placeholder="Where did you go?" />
        <CardDescription key="excerpt" className="h-auto line-clamp-4 text-left">Entry • {note.value}</CardDescription>
        <Row className="gap-2">
          <Button key="preview" className="w-16 grow" onClick={() => navigate("preview")}>Preview</Button>
          <Button key="clear" className="flex-1" variant="outline" onClick={() => note.clear()}>Clear</Button>
        </Row>
      </Screen>
      <Screen name="preview">
        <CardTitle className="text-left">Journal entry</CardTitle>
        <CardDescription key="full" className="h-auto text-left">Entry • {note.value}</CardDescription>
        <Button key="edit" variant="secondary" onClick={() => navigate("draft")}>Edit</Button>
      </Screen>
    </Card>
  </App>
);
