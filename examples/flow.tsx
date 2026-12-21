import { App, Button, Screen, Text, navigate } from "@rattlenative/core";

export default (
  <App title="Print studio">
    <Screen name="choose">
      <Text>Choose a paper stock</Text>
      <Button onClick={() => navigate("cotton")}>Cotton</Button>
      <Button onClick={() => navigate("recycled")}>Recycled</Button>
    </Screen>
    <Screen name="cotton">
      <Text>Cotton • 300 gsm</Text>
      <Text>A soft finish for letterpress.</Text>
      <Button onClick={() => navigate("recycled")}>Switch to recycled</Button>
    </Screen>
    <Screen name="recycled"><Text>Recycled • 200 gsm</Text></Screen>
    <Screen name="cotton"><Button onClick={() => navigate("choose")}>Start over</Button></Screen>
    <Screen name="recycled"><Button onClick={() => navigate("choose")}>Start over</Button></Screen>
  </App>
);
