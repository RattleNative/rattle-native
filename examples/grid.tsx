import { App, Column, Row, signal } from "@rattlenative/core";
import { Button, Card, CardDescription, CardTitle, Input } from "@rattlenative/ui";

const note = signal("");

export default (
  <App title="Sprint overview" className="bg-background">
    <Column key="board" className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 p-3 sm:p-4 md:p-5 gap-2 sm:gap-3 md:gap-4 bg-card rounded-2xl">
      <Card key="open" className="p-3 bg-muted">
        <Row className="md:grid-cols-1 gap-1">
          <CardDescription>Backlog</CardDescription>
          <CardTitle>12</CardTitle>
        </Row>
      </Card>
      <Card key="active" className="p-3 bg-muted">
        <Row className="md:grid-cols-1 gap-1">
          <CardDescription>In progress</CardDescription>
          <CardTitle>4</CardTitle>
        </Row>
      </Card>
      <Card key="done" className="p-3 sm:col-span-full md:col-span-1 bg-primary">
        <Row className="md:grid-cols-1 gap-1">
          <CardDescription className="text-primary-foreground">Completed</CardDescription>
          <CardTitle className="text-primary-foreground">28</CardTitle>
        </Row>
      </Card>
      <Input key="note" className="md:col-span-2" bind={note} placeholder="Add a sprint note" />
      <Button key="clear" variant="secondary" onClick={() => note.clear()}>Clear note</Button>
    </Column>
  </App>
);
