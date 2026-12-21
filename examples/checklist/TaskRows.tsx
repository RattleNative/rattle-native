import { Button, Checkbox, List, Row, type ListSignal, type StringSignal } from "@rattlenative/core";

export function TaskRows({ items, filter }: { items: ListSignal; filter: StringSignal }) {
  return (
    <List items={items} filter={filter} className="gap-2">
      {task => (
        <Row>
          <Checkbox>{task.text}</Checkbox>
          <Button onClick={task.up}>↑</Button>
          <Button onClick={task.down}>↓</Button>
          <Button onClick={task.remove}>×</Button>
        </Row>
      )}
    </List>
  );
}
