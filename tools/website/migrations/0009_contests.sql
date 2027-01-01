CREATE TABLE "duel" (
	"week" text NOT NULL,
	"round" smallint NOT NULL,
	"number" smallint NOT NULL,
	"one" text,
	"other" text,
	"games" jsonb NOT NULL,
	"winner" smallint,
	CONSTRAINT "duel_week_round_number_pk" PRIMARY KEY("week","round","number")
);
--> statement-breakpoint
CREATE TABLE "contest_entry" (
	"id" text PRIMARY KEY NOT NULL,
	"contest" text NOT NULL,
	"user_id" text NOT NULL,
	"name" text NOT NULL,
	"team" jsonb NOT NULL,
	"party" jsonb NOT NULL,
	"skills" text NOT NULL,
	"runs" jsonb NOT NULL,
	"version" text NOT NULL,
	"is_refused" boolean DEFAULT false NOT NULL,
	"entered_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE TABLE "frozen" (
	"name" text PRIMARY KEY NOT NULL,
	"version" text NOT NULL,
	"made_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE TABLE "frozen_file" (
	"version" text NOT NULL,
	"name" text NOT NULL,
	"kind" text NOT NULL,
	"tag" text NOT NULL,
	CONSTRAINT "frozen_file_version_name_pk" PRIMARY KEY("version","name")
);
--> statement-breakpoint
CREATE TABLE "frozen_part" (
	"version" text NOT NULL,
	"name" text NOT NULL,
	"number" integer NOT NULL,
	"bytes" "bytea" NOT NULL,
	CONSTRAINT "frozen_part_version_name_number_pk" PRIMARY KEY("version","name","number")
);
--> statement-breakpoint
CREATE TABLE "tournament" (
	"week" text PRIMARY KEY NOT NULL,
	"map" integer NOT NULL,
	"mode" text NOT NULL,
	"seeds" jsonb NOT NULL,
	"is_over" boolean DEFAULT false NOT NULL
);
--> statement-breakpoint
ALTER TABLE "duel" ADD CONSTRAINT "duel_week_tournament_week_fk" FOREIGN KEY ("week") REFERENCES "public"."tournament"("week") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "duel" ADD CONSTRAINT "duel_one_contest_entry_id_fk" FOREIGN KEY ("one") REFERENCES "public"."contest_entry"("id") ON DELETE set null ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "duel" ADD CONSTRAINT "duel_other_contest_entry_id_fk" FOREIGN KEY ("other") REFERENCES "public"."contest_entry"("id") ON DELETE set null ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "contest_entry" ADD CONSTRAINT "contest_entry_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "frozen_part" ADD CONSTRAINT "frozen_part_version_name_frozen_file_version_name_fk" FOREIGN KEY ("version","name") REFERENCES "public"."frozen_file"("version","name") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "duel_one" ON "duel" USING btree ("one");--> statement-breakpoint
CREATE INDEX "duel_other" ON "duel" USING btree ("other");--> statement-breakpoint
CREATE UNIQUE INDEX "contest_entry_once" ON "contest_entry" USING btree ("contest","user_id");--> statement-breakpoint
CREATE INDEX "contest_entry_of_user" ON "contest_entry" USING btree ("user_id");