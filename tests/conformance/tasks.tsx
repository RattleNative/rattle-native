import { App, Button, Checkbox, Input, List, Row, Text, signal } from "@rattlenative/core";

const draft = signal("");
const query = signal("");
const tasks = signal([]);

export default (
  <App title="Studio checklist">
    <Row>
      <Input key="draft" bind={draft} placeholder="New task" />
      <Button key="add" onClick={() => tasks.push(draft)}>Add task</Button>
    </Row>
    <Row>
      <Input key="search" bind={query} placeholder="Search tasks" />
      <Button key="clear" onClick={() => query.clear()}>Clear search</Button>
    </Row>
    <Text>{tasks.open} open   •   {tasks.done} completed</Text>
    <List key="tasks" items={tasks} filter={query}>
      {task => (
        <Row>
          <Checkbox>#{task.id}  {task.text}</Checkbox>
          <Button onClick={task.up}>↑</Button>
          <Button onClick={task.down}>↓</Button>
          <Button onClick={task.remove}>Remove</Button>
        </Row>
      )}
    </List>
  </App>
);
