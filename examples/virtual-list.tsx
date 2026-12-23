import { App, Button, Checkbox, List, Row, Text, signal } from "@rattlenative/core";

const tasks = signal([]);

export default (
  <App title="Studio checklist">
    <Text>{tasks.open} open   •   {tasks.done} completed</Text>
    <List key="tasks" items={tasks}>
      {task => (
        <Row>
          <Checkbox>{task.text}</Checkbox>
          <Button onClick={task.up}>↑</Button>
          <Button onClick={task.down}>↓</Button>
          <Button onClick={task.remove}>Remove</Button>
        </Row>
      )}
    </List>
  </App>
);
