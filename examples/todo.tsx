import { App, Button, Checkbox, Input, List, Row, Text, persist, signal } from "@rattlenative/core";

const draft = signal("");
const query = signal("");
const tasks = signal([]);
persist(tasks, "todo");

export default (
  <App title="My tasks">
    <Row>
      <Input key="draft" bind={draft} placeholder="What needs doing?" />
      <Button key="add" onClick={() => tasks.push(draft)}>Add task</Button>
    </Row>
    <Row>
      <Input key="search" bind={query} placeholder="Search tasks" />
      <Button key="clear" onClick={() => query.clear()}>Clear</Button>
    </Row>
    <Text>{tasks.open} open   •   {tasks.done} completed</Text>
    <List key="tasks" items={tasks} filter={query}>
      {task => (
        <Row>
          <Checkbox>{task.text}</Checkbox>
          <Button onClick={task.up}>↑</Button>
          <Button onClick={task.down}>↓</Button>
          <Button onClick={task.remove}>×</Button>
        </Row>
      )}
    </List>
  </App>
);
