import { App, Button, Column, Row, Screen, Text, navigate } from "@rattlenative/core";

export default (
  <App title="Design board">
    <Row key="board">
      <Column key="work">
        <Text>In progress</Text>
        <Screen name="working">
          <Column key="card">
            <Text key="task">App icons</Text>
            <Button key="toggle" onClick={() => navigate("completed")}>Finish</Button>
          </Column>
        </Screen>
        <Screen name="completed"><Text>All clear</Text></Screen>
      </Column>
      <Column key="done">
        <Text>Completed</Text>
        <Screen name="working"><Text>No items</Text></Screen>
        <Screen name="completed">
          <Column key="card">
            <Text key="task">App icons</Text>
            <Button key="toggle" onClick={() => navigate("working")}>Reopen</Button>
          </Column>
        </Screen>
      </Column>
    </Row>
    <Screen name="working"><Text>1 task left</Text></Screen>
    <Screen name="completed"><Text>All tasks complete</Text></Screen>
  </App>
);
