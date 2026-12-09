import { accountsBridge } from './accounts';
import { agentBridge } from './agent';
import { campusBridge } from './campus';
import { communityBridge } from './community';
import { coreBridge, native } from './core';
import { lmsDriveBridge } from './lmsDrive';
import { teamworkBridge } from './teamwork';
import { workbenchBridge } from './workbench';

export {
  accountsBridge,
  agentBridge,
  campusBridge,
  communityBridge,
  coreBridge,
  lmsDriveBridge,
  native,
  teamworkBridge,
  workbenchBridge,
};

export const bridge = {
  ...coreBridge,
  ...accountsBridge,
  ...campusBridge,
  ...lmsDriveBridge,
  ...workbenchBridge,
  ...agentBridge,
  ...communityBridge,
  ...teamworkBridge,
};
