import { seriesApi } from './series';
import { publisherApi } from './publisher';
import { entryApi } from './entry';
import { configApi } from './config';
import { coversApi } from './covers';
import { storageApi } from './storage';

export const api = { ...seriesApi, ...publisherApi, ...entryApi, ...configApi, ...coversApi, ...storageApi };
