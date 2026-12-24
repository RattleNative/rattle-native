import { App, Column, Row, Screen, navigate, signal } from "@rattlenative/core";
import { Badge, Button, Card, CardDescription, CardTitle, Input } from "@rattlenative/ui";

const note = signal("");

export default (
  <App title="Team workspace" className="bg-background">
    <Column key="shell" className="grid grid-cols-1 md:grid-cols-3 gap-3 md:gap-4 p-0 bg-background">
      <Row key="toolbar" className="md:hidden gap-2">
        <Button key="write" variant="secondary" onClick={() => navigate("draft")}>Draft</Button>
        <Button key="read" variant="outline" onClick={() => navigate("preview")}>Preview</Button>
      </Row>
      <Card key="sidebar" className="hidden md:flex p-4 min-h-64 bg-muted">
        <CardDescription className="text-left font-semibold">WORKSPACE</CardDescription>
        <Button key="editor" variant="secondary" onClick={() => navigate("draft")}>Draft</Button>
        <Button key="reader" variant="outline" onClick={() => navigate("preview")}>Preview</Button>
      </Card>
      <Card key="main" className="md:col-span-2 p-4 sm:p-5 min-h-64">
        <Screen name="draft">
          <Row className="items-center gap-2">
            <CardTitle className="flex-1 text-left">Weekly update</CardTitle>
            <Badge key="status" className="hidden sm:block w-20" variant="secondary">Internal</Badge>
          </Row>
          <CardDescription className="text-left truncate">Share a highlight with your team.</CardDescription>
          <Input key="note" bind={note} placeholder="What changed this week?" />
          <Button key="clear" onClick={() => note.clear()}>Clear draft</Button>
        </Screen>
        <Screen name="preview">
          <CardTitle className="text-left">Team preview</CardTitle>
          <CardDescription key="summary" className="text-left line-clamp-3">Update • {note.value}</CardDescription>
          <Button key="back" onClick={() => navigate("draft")}>Continue editing</Button>
        </Screen>
      </Card>
    </Column>
  </App>
);
