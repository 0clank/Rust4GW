// What the pages ask the server about collections of teams.

import { createServerFn } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { signedIn, withStore } from "../../server/asked";
import { theAuth, whoIs } from "../../server/auth";
import { testedWithName } from "../../server/boards";
import {
  adding,
  addTeam,
  changeCollection,
  changing,
  collectionsWith,
  contentsOf,
  copyCollection,
  deleteCollection,
  idOfOne,
  linesToCopy,
  listCollections,
  makeCollection,
  making,
  oneCollection,
  ownCollections,
  removeTeam,
  removing,
  reportCollection,
  reportingOne,
  saveCollection,
  saving,
  source,
  teamFrom,
} from "../../server/collections";
import { theGame } from "../../server/game";
import { KNOWS } from "../../server/knows";
import { Limit } from "../../server/limits";
import { linesOfOurs, ourCollections, rowOf } from "../../server/our-collections";
import { refuse } from "../../server/refuse";
import type { Collection, CollectionRow, OwnCollection } from "./collections";

const asking = createServerFn({ method: "GET" }).middleware([withStore]);
const doing = createServerFn({ method: "POST" }).middleware([signedIn]);
const asker = async () => whoIs(theAuth, getRequest().headers);

const ourOne = async (id: string) => (await ourCollections(KNOWS)).find((it) => it.about.id === id);

/** Those of players first, and then ours. */
export const askCollections = asking.handler(async ({ context: { store } }): Promise<CollectionRow[]> => {
  const me = await asker();
  const [theirs, ours] = await Promise.all([listCollections(store, me?.id ?? null), ourCollections(KNOWS)]);
  return [...theirs, ...ours.map(rowOf)];
});

export const askCollection = asking.validator(idOfOne).handler(async ({ data: { id }, context: { store } }): Promise<Collection | null> => (await ourOne(id))?.about ?? oneCollection(store, id, await asker()));

/** All teams of a collection by their lines, as text, because the server does not say what a team is. */
export const askTeamsIn = asking.validator(idOfOne).handler(async ({ data: { id }, context: { store } }): Promise<string> => {
  const ours = await ourOne(id);
  return JSON.stringify(ours ? Object.fromEntries(ours.teams) : await contentsOf(store, id, await asker()));
});

/** For the page of a shared team. */
export const askCollectionsWith = asking.validator(idOfOne).handler(({ data: { id }, context: { store } }) => collectionsWith(store, id));

export const askOwn = createServerFn({ method: "GET" })
  .middleware([signedIn])
  .validator(source)
  .handler(({ data, context: { store, me } }): Promise<OwnCollection[]> => ownCollections(store, me.id, data));

const changes = new Limit(300, 10);
const often = (me: string, much = 1) => {
  if (!changes.allows(me, much)) refuse(429, "That was too often. Wait a few minutes.");
};
/** So many changes a new collection counts for. */
const NEW = 10;

export const makeThis = doing.validator(making).handler(({ data, context: { store, me } }) => {
  often(me.id, NEW);
  return makeCollection(store, me.id, data);
});
export const copyThis = doing.validator(idOfOne).handler(async ({ data: { id }, context: { store, me } }) => {
  often(me.id, NEW);
  const ours = await ourOne(id);
  const from = ours ? linesOfOurs(ours) : await linesToCopy(store, id, me);
  if (!from) throw new Error("This collection is not there any more.");
  return copyCollection(store, me, from);
});
export const addThis = doing.validator(adding).handler(async ({ data: { id, team }, context: { store, me } }) => {
  often(me.id);
  return addTeam(store, me.id, id, await teamFrom(store, await theGame(), team, (tested) => testedWithName(store, tested)));
});
export const removeThis = doing.validator(removing).handler(({ data, context: { store, me } }) => {
  often(me.id);
  return removeTeam(store, me.id, data);
});
export const changeThis = doing.validator(changing).handler(({ data, context: { store, me } }) => {
  often(me.id);
  return changeCollection(store, me.id, data);
});
export const deleteThis = doing.validator(idOfOne).handler(({ data: { id }, context: { store, me } }) => deleteCollection(store, me.id, id));
export const saveThis = doing.validator(saving).handler(({ data, context: { store, me } }) => {
  often(me.id);
  return saveCollection(store, me, data);
});

const reports = new Limit(10, 60);
export const reportThis = doing.validator(reportingOne).handler(({ data, context: { store, me } }) => {
  if (!reports.allows(me.id)) refuse(429, "That was too often. Wait an hour.");
  return reportCollection(store, me, data);
});
