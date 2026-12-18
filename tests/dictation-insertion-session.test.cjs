"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const { TranscriptInsertionSession } = require("../packages/bridge-contract/insertion.cjs");

function makeLease() {
  const calls = [];
  let valid = true;
  const lease = {
    isValid: () => valid,
    insertProvisional: value => calls.push(["insertProvisional", value]),
    replaceProvisional: value => calls.push(["replaceProvisional", value]),
    commitProvisional: value => calls.push(["commitProvisional", value]),
    insertFinal: value => calls.push(["insertFinal", value]),
    rollbackProvisional: value => calls.push(["rollbackProvisional", value]),
    close: value => calls.push(["close", value])
  };
  return { lease, calls, invalidate: () => { valid = false; } };
}
const e=(type,eventSequence,fields={})=>({version:1,sessionId:"insertion-session",eventSequence,type,...fields});
const started=()=>e("started",1,{recognitionMode:"utterance"});

test("pins provisional revisions to the same product-owned insertion target",()=>{
  const {lease,calls}=makeLease();
  const session=new TranscriptInsertionSession({sessionId:"insertion-session",lease});
  assert.equal(session.apply(started()).accepted,true);
  assert.equal(session.apply(e("partial",2,{segmentId:"s1",revision:1,text:"hello"})).accepted,true);
  assert.equal(session.apply(e("partial",3,{segmentId:"s1",revision:2,text:"hello world"})).accepted,true);
  assert.equal(session.apply(e("final",4,{segmentId:"s1",revision:3,text:"Hello world."})).accepted,true);
  assert.equal(session.apply(e("stopped",5)).accepted,true);
  assert.deepEqual(calls.map(x=>x[0]),[
    "insertProvisional","replaceProvisional","commitProvisional","close"
  ]);
  assert.equal(calls[2][1].text,"Hello world.");
  assert.equal(session.isClosed,true);
  assert.equal(session.closeReason,"stopped");
});

test("Stop commits the last provisional utterance if a final event was not emitted",()=>{
  const {lease,calls}=makeLease();
  const session=new TranscriptInsertionSession({sessionId:"insertion-session",lease});
  session.apply(started());
  session.apply(e("partial",2,{segmentId:"s1",revision:4,text:"last words"}));
  session.apply(e("stopped",3));
  assert.deepEqual(calls.map(x=>x[0]),["insertProvisional","commitProvisional","close"]);
  assert.deepEqual(calls[1][1],{segmentId:"s1",revision:4});
});

test("Cancel rolls back only provisional text and leaves final text committed",()=>{
  const {lease,calls}=makeLease();
  const session=new TranscriptInsertionSession({sessionId:"insertion-session",lease});
  session.apply(started());
  session.apply(e("final",2,{segmentId:"final-1",revision:1,text:"Keep this."}));
  session.apply(e("partial",3,{segmentId:"partial-1",revision:2,text:"discard this"}));
  session.apply(e("cancelled",4));
  assert.deepEqual(calls.map(x=>x[0]),["insertFinal","insertProvisional","rollbackProvisional","close"]);
  assert.equal(calls[2][1].segmentId,"partial-1");
});

test("Failure rolls back provisional text and keeps prior final text",()=>{
  const {lease,calls}=makeLease();
  const session=new TranscriptInsertionSession({sessionId:"insertion-session",lease});
  session.apply(started());
  session.apply(e("final",2,{segmentId:"final-1",revision:1,text:"Committed"}));
  session.apply(e("partial",3,{segmentId:"pending",revision:1,text:"Uncommitted"}));
  session.apply(e("failed",4,{code:"recognition-failed"}));
  assert.deepEqual(calls.map(x=>x[0]),["insertFinal","insertProvisional","rollbackProvisional","close"]);
});

test("rejects another session, stale sequence and stale/final segment revisions",()=>{
  const {lease,calls}=makeLease();
  const session=new TranscriptInsertionSession({sessionId:"insertion-session",lease});
  session.apply(started());
  assert.equal(session.apply({...e("partial",2,{segmentId:"s",revision:1,text:"wrong"}),sessionId:"other"}).reason,"wrong-session");
  assert.equal(session.apply(e("partial",2,{segmentId:"s",revision:2,text:"second"})).accepted,true);
  assert.equal(session.apply(e("partial",2,{segmentId:"s",revision:3,text:"stale sequence"})).reason,"stale-event");
  assert.equal(session.apply(e("partial",3,{segmentId:"s",revision:2,text:"stale revision"})).reason,"stale-revision");
  assert.equal(session.apply(e("final",4,{segmentId:"s",revision:3,text:"final"})).accepted,true);
  assert.equal(session.apply(e("partial",5,{segmentId:"s",revision:4,text:"rewrite final"})).reason,"segment-final");
  assert.deepEqual(calls.map(x=>x[0]),["insertProvisional","commitProvisional"]);
});

test("does not insert into a target after the product invalidates its target lease",()=>{
  const {lease,calls,invalidate}=makeLease();
  const session=new TranscriptInsertionSession({sessionId:"insertion-session",lease});
  session.apply(started());
  invalidate();
  assert.deepEqual(session.apply(e("partial",2,{segmentId:"s",revision:1,text:"must not be inserted"})),
    {accepted:false,reason:"target-invalid"});
  assert.deepEqual(calls.map(x=>x[0]),["close"]);
  assert.equal(session.isClosed,true);
});

test("an insertion failure aborts the lease and rolls back provisional text",()=>{
  const {lease,calls}=makeLease();
  lease.replaceProvisional=()=>{throw new Error("editor error must not escape");};
  const session=new TranscriptInsertionSession({sessionId:"insertion-session",lease});
  session.apply(started());
  session.apply(e("partial",2,{segmentId:"s",revision:1,text:"provisional"}));
  assert.deepEqual(session.apply(e("partial",3,{segmentId:"s",revision:2,text:"replace"})),
    {accepted:false,reason:"insertion-failed"});
  assert.equal(session.isClosed,true);
  assert.deepEqual(calls.map(x=>x[0]),["insertProvisional","rollbackProvisional","close"]);
});

test("rejects transcript events before Started and closes the lease once",()=>{
  const {lease,calls}=makeLease();
  const session=new TranscriptInsertionSession({sessionId:"insertion-session",lease});
  assert.equal(session.apply(e("partial",1,{segmentId:"s",revision:1,text:"no"})).reason,"not-started");
  session.cancel();
  session.cancel();
  assert.deepEqual(calls.map(x=>x[0]),["close"]);
});


test("aborts and rolls back when a session exceeds the bounded segment count", () => {
  const { lease, calls } = makeLease();
  const session = new TranscriptInsertionSession({ sessionId: "insertion-session", lease });
  session.apply(started());
  for (let index = 0; index < 4096; index += 1) {
    const result = session.apply(e("partial", index + 2, {
      segmentId: `segment-${index}`,
      revision: 1,
      text: "x"
    }));
    assert.equal(result.accepted, true, `segment ${index} should fit within the limit`);
  }
  const rejected = session.apply(e("partial", 4098, {
    segmentId: "one-too-many",
    revision: 1,
    text: "x"
  }));
  assert.deepEqual(rejected, { accepted: false, reason: "segment-limit" });
  assert.equal(session.isClosed, true);
  assert.equal(calls.filter(([name]) => name === "insertProvisional").length, 4096);
  assert.equal(calls.filter(([name]) => name === "rollbackProvisional").length, 4096);
  assert.equal(calls.filter(([name]) => name === "close").length, 1);
});
