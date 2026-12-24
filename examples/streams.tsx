import { App, Checkbox, List, Row, Screen, ScrollArea, navigate, signal, theme } from "@rattlenative/core";
import { Button, Card, CardDescription, CardTitle, Input } from "@rattlenative/ui";

const tasks = signal([]);
const query = signal("");
const draft = signal("");

theme({ item: { padding: 4, radius: 12 } });

export default (
  <App title="Task explorer" className="bg-background">
    <Screen name="explore">
      <Row className="gap-2">
        <Button key="summary" variant="secondary" onClick={() => navigate("summary")}>Summary</Button>
        <Input key="draft" bind={draft} className="flex-1" placeholder="New task" />
        <Button key="add" onClick={() => tasks.push(draft)}>Add</Button>
      </Row>
      <Row className="gap-3">
        <Card className="flex-1 gap-2 p-2">
          <CardTitle className="text-left">All tasks</CardTitle>
          <ScrollArea key="all" className="flex-1">
            <List items={tasks} className="gap-2">
              {task => <Checkbox>{task.text}</Checkbox>}
            </List>
          </ScrollArea>
        </Card>
        <Card className="flex-1 gap-2 p-2">
          <Input key="query" bind={query} placeholder="Filter tasks" />
          <ScrollArea className="flex-1">
            <List key="results" items={tasks} filter={query} className="gap-2">
              {task => <Checkbox>{task.text}</Checkbox>}
            </List>
          </ScrollArea>
        </Card>
      </Row>
    </Screen>
    <Screen name="summary">
      <Card>
        <CardTitle>All tasks</CardTitle>
        <CardDescription>{tasks.open} open   •   {tasks.done} completed</CardDescription>
        <Button key="back" onClick={() => navigate("explore")}>Back to lists</Button>
      </Card>
    </Screen>
  </App>
);
