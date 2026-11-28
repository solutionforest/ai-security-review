import { gql } from 'graphql-tag';

export const typeDefs = gql`
  type User {
    id: ID!
    email: String!
    apiToken: String!
    friends: [User!]!
  }

  type Query {
    user(id: ID!): User
    allUsers(limit: Int): [User!]!
  }
`;

export const resolvers = {
  Query: {
    user: (_parent: unknown, args: { id: string }, ctx: { db: any }) => {
      return ctx.db.users.findById(args.id);
    },
    allUsers: (_parent: unknown, args: { limit?: number }, ctx: { db: any }) => {
      return ctx.db.users.findMany({ take: args.limit });
    },
  },
};
