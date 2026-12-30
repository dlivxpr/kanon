import { type Accessor, type ClockSnapshotDto, KanonWorkspace } from "kanon-native";
import { mount, signal, Text, View } from "nsh";

import { BareButton } from "../src/ui";

const revSignal = signal(0);
const prefRevSignal = signal(0);
const editorRevSignal = signal(0);
const clockText = signal("");

let ws: KanonWorkspace | null = null;
const revAccessor = signal<Accessor<number> | null>(null);
const prefRevAccessor = signal<Accessor<number> | null>(null);
const editorRevAccessor = signal<Accessor<number> | null>(null);
const clockAccessor = signal<Accessor<ClockSnapshotDto> | null>(null);

async function init(): Promise<void> {
  ws = KanonWorkspace.openInMemory("2026-11-20 10:15");
  const [rev, prefRev, editorRev, clock] = await Promise.all([
    ws.revision(),
    ws.preferencesRevision(),
    ws.editorRevision(),
    ws.clockNow(),
  ]);
  revAccessor.set(rev);
  prefRevAccessor.set(prefRev);
  editorRevAccessor.set(editorRev);
  clockAccessor.set(clock);
  readySignal.set(true);
}

const readySignal = signal(false);

function BridgeProbe() {
  return (
    <View class="gap-2 p-4">
      <BareButton testID="btn-init" onPress={() => void init()}>
        <Text>init</Text>
      </BareButton>
      <BareButton
        testID="btn-domain-write"
        onPress={() => {
          ws?.createTask({ title: "域写入任务" });
        }}
      >
        <Text>domain-write</Text>
      </BareButton>
      <BareButton
        testID="btn-pref-write"
        onPress={() => {
          ws?.setPreference("accent", "cobalt");
        }}
      >
        <Text>pref-write</Text>
      </BareButton>
      <BareButton
        testID="btn-editor-lock"
        onPress={() => {
          if (!ws) return;
          const book = ws.createKnowledgeBase("测试手册");
          const doc = ws.createDocument(book.id, null, "锁测试");
          ws.acquireEditorLock(1, doc.id);
        }}
      >
        <Text>editor-lock</Text>
      </BareButton>
      <BareButton
        testID="btn-advance-clock"
        onPress={() => {
          ws?.advanceClock("2026-11-20 10:30");
        }}
      >
        <Text>advance-clock</Text>
      </BareButton>
      <BareButton
        testID="btn-dispose"
        onPress={() => {
          ws?.dispose();
          ws = null;
        }}
      >
        <Text>dispose</Text>
      </BareButton>

      <Text testID="ready">{readySignal() ? "yes" : "no"}</Text>
      <Text testID="live-rev">{String(revAccessor()?.() ?? revSignal())}</Text>
      <Text testID="live-pref-rev">{String(prefRevAccessor()?.() ?? prefRevSignal())}</Text>
      <Text testID="live-editor-rev">{String(editorRevAccessor()?.() ?? editorRevSignal())}</Text>
      <Text testID="live-clock">{clockAccessor()?.().now ?? clockText()}</Text>
    </View>
  );
}

mount(BridgeProbe);
