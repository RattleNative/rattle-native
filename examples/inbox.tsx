import { App, Button, Checkbox, Column, List, Row, Screen, navigate, signal, theme } from "@rattlenative/core";
import { Badge, Button as ActionButton, Card, CardDescription, CardTitle, Input } from "@rattlenative/ui";

const tasks = signal([]);
const query = signal("");
const draft = signal("");

theme({ item: { padding: 4, radius: 14 } });

export default (
  <App title="Project inbox" className="bg-background">
    <Column key="shell" className="grid grid-cols-1 md:grid-cols-4 gap-3 p-0 bg-background">
      <Row key="toolbar" className="md:hidden gap-2">
        <ActionButton key="inbox" variant="secondary" onClick={() => navigate("tasks")}>Tasks</ActionButton>
        <ActionButton key="stats" variant="outline" onClick={() => navigate("summary")}>Summary</ActionButton>
      </Row>
      <Card key="sidebar" className="hidden md:flex p-4 bg-muted">
        <CardDescription className="text-left font-semibold">WORKSPACE</CardDescription>
        <ActionButton key="list" variant="secondary" onClick={() => navigate("tasks")}>Tasks</ActionButton>
        <ActionButton key="report" variant="outline" onClick={() => navigate("summary")}>Summary</ActionButton>
      </Card>
      <Card key="main" className="md:col-span-3 p-2 gap-2">
        <Screen name="tasks">
          <Row className="gap-2">
            <Input key="query" bind={query} placeholder="Search tasks" className="flex-1" />
            <ActionButton key="reset" variant="outline" className="w-20" onClick={() => query.clear()}>Reset</ActionButton>
          </Row>
          <Row className="gap-2">
            <Input key="draft" bind={draft} placeholder="New task" className="flex-1" />
            <ActionButton key="add" className="w-20" onClick={() => tasks.push(draft)}>Add</ActionButton>
          </Row>
          <CardDescription key="counts" className="text-left">{tasks.open} open   •   {tasks.done} completed</CardDescription>
          <List key="queue" className="gap-3" items={tasks} filter={query}>
            {task => (
              <Row>
                <Checkbox>{task.text}</Checkbox>
                <Button onClick={task.up}>↑ Up</Button>
                <Button onClick={task.remove}>Remove</Button>
              </Row>
            )}
          </List>
        </Screen>
        <Screen name="summary">
          <CardTitle className="text-left">All tasks</CardTitle>
          <Badge variant="secondary">{tasks.open} open</Badge>
          <Badge>{tasks.done} completed</Badge>
          <ActionButton key="back" variant="outline" onClick={() => navigate("tasks")}>Back to tasks</ActionButton>
        </Screen>
      </Card>
    </Column>
  </App>
);
