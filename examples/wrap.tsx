import { App, Row, Screen, navigate, signal } from "@rattlenative/core";
import { Button, Card, CardDescription, CardTitle, Input } from "@rattlenative/ui";

const note = signal("");

export default (
  <App title="Field notes" className="bg-background">
    <Card key="card">
      <Screen name="draft">
        <CardTitle key="title" className="text-left truncate">Draft • {note.value}</CardTitle>
        <CardDescription key="hint" className="text-left line-clamp-2">
          Write a note about the places you visited. Preview your note before returning to the editor.
        </CardDescription>
        <Row key="actions" className="flex-wrap gap-2 items-center justify-end">
          <Input key="note" className="min-w-48" bind={note} placeholder="Add a note" />
          <Button key="clear" className="w-20" variant="outline" onClick={() => note.clear()}>Clear</Button>
          <Button key="review" className="w-28" onClick={() => navigate("preview")}>Preview</Button>
        </Row>
      </Screen>
      <Screen name="preview">
        <CardTitle className="text-left">Preview</CardTitle>
        <CardDescription key="summary" className="text-left line-clamp-3">Note • {note.value}</CardDescription>
        <Row className="justify-end">
          <Button key="edit" className="w-28" onClick={() => navigate("draft")}>Edit</Button>
        </Row>
      </Screen>
    </Card>
  </App>
);
